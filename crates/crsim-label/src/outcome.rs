//! A replay's outcome on crsim: its battle run with every recorded command queued, as crsim-smoke runs it
//! for the triage, plus the winner and each team's crowns at the end.
//!
//! The line holds no player identity: the refusal text keeps each `name=value` field's name only.

use std::sync::Arc;

use serde_json::{Value, json};

use crsim_core::battle::replay::replay_battle;
use crsim_core::battle::replay::replay_scenario::ReplayScenario;
use crsim_core::battle::replay::scenario_shape::ScenarioShape;
use crsim_core::battle::r#match::ladder_match::LadderMatch;
use crsim_core::battle::unit::standard1v1_battle::Standard1v1Battle;
use crsim_core::battle::unit::world_events::trace_window::TraceWindow;
use crsim_env::fault;
use crsim_env::replay_run::Run;
use crsim_tables::Refusal;
use crsim_tables::battle::data::game_tables::GameTables;
use crsim_tables::jnode::JNode;

use crate::digest;

mod best_of;

/// Ticks run past the replay's `endTick` before a battle that has not ended is "no end".
pub const PAST_END: i32 = 20;

/// The outcome line of one replay document: `id`, `gamemode`, `players`, `endTick`, `status` (completed,
/// no end, refused, error). A completed run adds `ticks`, `winner` (-1 a draw), `crowns` per team, `end_by`
/// (king, timer, crown: an overtime crown, other) and `timer_ended`; crsim-outcome's own run also adds the
/// final state's `digest` and `tl`, a digest every `digest::EVERY` ticks.
pub fn outcome(id: &str, scenario: &Value, tables: &Arc<GameTables>) -> Value {
    outcome_traced(id, scenario, tables, None)
}

/// `outcome`, writing the libg-keyed trace of the window's ticks (crsim-outcome `--trace`).
pub fn outcome_traced(id: &str, scenario: &Value, tables: &Arc<GameTables>, tracer: Option<&mut TraceWindow<'_>>) -> Value {
    let end_tick = scenario["endTick"].as_i64().unwrap_or(0) as i32;
    let marked = crate::scrub::refusal(scenario).map(|(feature, input)| Stop::Refused(format!("{feature}: {input}")));
    let caught = match marked {
        Some(stop) => Ok(Err(stop)),
        None => std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(scenario, tables, end_tick, tracer))),
    };
    let result = match caught {
        Ok(result) => result,
        Err(payload) => Err(match payload.downcast::<Refusal>() {
            Ok(refusal) => Stop::Refused(refusal.message().to_owned()),
            Err(_) => Stop::Error("panicked".into()),
        }),
    };
    line(id, scenario, result)
}

/// `outcome`'s line from a labelled run's `End` (`past_end`), else from crsim-outcome's own run of the replay;
/// plus `mirror_fs`, the labelled run's `Labels::mirror_fs`, where it is above 0.
pub fn labelled(id: &str, scenario: &Value, tables: &Arc<GameTables>, ended: Option<End>, mirror_fs: i32) -> Value {
    let mut line = match ended {
        Some(end) => line(id, scenario, Ok(end)),
        None => outcome(id, scenario, tables),
    };
    if mirror_fs > 0 {
        line.as_object_mut().expect("an object").insert("mirror_fs".into(), json!(mirror_fs));
    }
    line
}

/// A labelled run that stopped unrefused, stepped on past the replay's end as `run` steps it. None where only
/// `run`'s own command queueing tells the end: no endTick, a command given at or after it, a refusal.
pub fn past_end(run: &mut Run) -> Option<End> {
    if run.end_tick < 0 || run.commands_from(run.end_tick) > 0 {
        return None;
    }
    let limit = run.end_tick + PAST_END;
    let over = fault::caught(|| run.step_past_end(limit)).ok()?.ok()?;
    let (ticks, draft) = (run.tick(), run.plan.draft_ticks);
    let battle = run.env.battle_mut();
    if !over {
        return Some(End::no_end(ticks, draft));
    }
    fault::caught(|| End::completed(battle, ticks, draft, Vec::new())).ok()
}

fn line(id: &str, scenario: &Value, result: Result<End, Stop>) -> Value {
    let battle = &scenario["battle"];
    let players = battle.as_object().map_or(0, |b| b.keys().filter(|k| is_deck_key(k)).count());
    let end_tick = scenario["endTick"].as_i64().unwrap_or(0) as i32;
    let mut line = json!({"id": id, "gamemode": battle["gamemode"], "players": players, "endTick": end_tick});
    let fields = line.as_object_mut().expect("an object");
    match result {
        Ok(end) => {
            fields.insert("status".into(), json!(end.status));
            fields.insert("ticks".into(), json!(end.ticks));
            if end.draft > 0 {
                fields.insert("draft".into(), json!(end.draft));
            }
            if end.status == "completed" {
                fields.insert("winner".into(), json!(end.winner));
                fields.insert("crowns".into(), json!(end.crowns));
                fields.insert("end_by".into(), json!(end.end_by));
                fields.insert("timer_ended".into(), json!(end.end_by == "timer"));
            }
            if let Some(digest) = end.digest {
                fields.insert("digest".into(), json!(digest));
                fields.insert("tl".into(), json!(end.timeline));
            }
        }
        Err(Stop::Refused(message)) => {
            let message = message.strip_prefix("refused: ").unwrap_or(&message).to_owned();
            let (feature, given) = message.split_once(": ").unwrap_or((&message, ""));
            fields.insert("status".into(), json!("refused"));
            fields.insert("feature".into(), json!(scrub(feature)));
            fields.insert("input".into(), json!(input(given)));
        }
        Err(Stop::Error(message)) => {
            fields.insert("status".into(), json!("error"));
            fields.insert("error".into(), json!(scrub(&message).chars().take(200).collect::<String>()));
        }
    }
    line
}

fn is_deck_key(key: &str) -> bool {
    key.len() == 5 && key.starts_with("deck") && key.as_bytes()[4].is_ascii_digit()
}

pub struct End {
    status: &'static str,
    ticks: i32,
    /// The pick or draft phase's steps, which `ticks` (battle steps) leaves out of the replay's endTick.
    draft: i32,
    winner: i32,
    crowns: [i32; 2],
    end_by: &'static str,
    /// crsim-outcome's own run only (`run`): the final state's digest and the timeline digests.
    digest: Option<String>,
    timeline: Vec<String>,
}

impl End {
    fn no_end(ticks: i32, draft: i32) -> Self {
        End { status: "no end", ticks, draft, winner: -1, crowns: [0, 0], end_by: "", digest: None, timeline: Vec::new() }
    }

    fn completed(battle: &mut Standard1v1Battle, ticks: i32, draft: i32, timeline: Vec<String>) -> Self {
        let (winner, crowns) = (winner(battle), crowns(battle));
        let end_by = end_by(battle, crowns);
        let digest = (!timeline.is_empty()).then(|| digest::state(battle));
        End { status: "completed", ticks, draft, winner, crowns, end_by, digest, timeline }
    }
}

enum Stop {
    Refused(String),
    Error(String),
}

fn run(scenario: &Value, tables: &Arc<GameTables>, end_tick: i32, mut tracer: Option<&mut TraceWindow<'_>>) -> Result<End, Stop> {
    let refused = |m: String| Stop::Refused(m);
    let plan = ReplayScenario::new(tables, ScenarioShape::Replay)
        .translate(JNode::new(scenario))
        .map_err(|e| refused(e.into_refusal().message().to_owned()))?;
    if plan.best_of.is_some() {
        return best_of::run(&plan, tables, end_tick);
    }
    let mut battle = replay_battle::arena(tables, &plan).map_err(|e| refused(e.message().to_owned()))?;
    replay_battle::start_match(&mut battle, &plan).map_err(|e| refused(e.message().to_owned()))?;
    replay_battle::queue_commands(&mut battle, &plan, 0).map_err(|e| refused(e.message().to_owned()))?;
    let (mut executed, mut checked) = (0, 0);
    // Seeded with the start state, so a completed run's timeline is never empty (`End::completed`).
    let mut timeline = vec![digest::short(&battle)];
    if tracer.is_some() {
        battle.world.random.keep_draws();
    }
    loop {
        let tick = battle.battle.tick();
        // The battle stops ticking once it ends: smoke's "tick T after N steps", T the triage's end tick.
        if tick != executed {
            return Ok(End::completed(&mut battle, tick, plan.draft_ticks, timeline));
        }
        if executed >= end_tick + PAST_END {
            return Ok(End::no_end(executed, plan.draft_ticks));
        }
        match tracer.as_deref_mut() {
            Some(t) => traced_step(&mut battle, t, tick),
            None => battle.step(),
        }
        executed += 1;
        checked = replay_battle::check_items(&battle, &plan, checked)
            .map_err(|e| refused(e.refusal().message().to_owned()))?;
        if executed % digest::EVERY == 0 {
            timeline.push(digest::short(&battle));
        }
    }
}

/// One step with the trace armed; a refusal's calls are written before it unwinds on.
fn traced_step(battle: &mut Standard1v1Battle, t: &mut TraceWindow<'_>, tick: i32) {
    t.arm(&mut battle.world, tick);
    let stepped = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| battle.step()));
    let drawn = battle.world.random.drain_draws();
    let written = t.flush(&mut battle.world, tick, &drawn);
    if let Err(payload) = stepped {
        std::panic::resume_unwind(payload);
    }
    written.expect("the trace file");
}

fn winner(battle: &Standard1v1Battle) -> i32 {
    battle.ladder().map_or(-1, LadderMatch::winner)
}

fn crowns(battle: &mut Standard1v1Battle) -> [i32; 2] {
    [LadderMatch::crowns(&mut battle.world, 0), LadderMatch::crowns(&mut battle.world, 1)]
}

/// What ended a completed battle: a king tower (3 crowns), the clock (regulation with a crown lead, or
/// overtime's tiebreak), an overtime crown, or other (touchdown modes, no ladder).
fn end_by(battle: &Standard1v1Battle, crowns: [i32; 2]) -> &'static str {
    let Some(ladder) = battle.ladder() else { return "other" };
    if ladder.touchdown().is_some() {
        "other"
    } else if crowns.contains(&3) {
        "king"
    } else if ladder.timeline.time_up() {
        "timer"
    } else if ladder.timeline.overtime() {
        "crown"
    } else {
        "other"
    }
}

/// Drops every `=value` and folds long digit runs, so no name or id of the replay reaches the line.
pub fn scrub(text: &str) -> String {
    let words = text.split(' ').map(|w| match w.split_once('=') {
        Some((key, _)) => format!("{key}=…"),
        None => w.to_owned(),
    });
    let mut out = String::new();
    let mut digits = String::new();
    for c in words.collect::<Vec<_>>().join(" ").chars().chain(std::iter::once(' ')) {
        if c.is_ascii_digit() {
            digits.push(c);
            continue;
        }
        out.push_str(if digits.len() >= 6 { "N" } else { &digits });
        digits.clear();
        out.push(c);
    }
    out.pop();
    out
}

/// A refusal's input: a replay field's path (`field_path`), or, for text with no `field=value` (a column
/// list such as `[A, B]`), the text scrubbed and capped.
fn input(given: &str) -> String {
    if given.contains('=') {
        field_path(given)
    } else {
        scrub(given).chars().take(400).collect()
    }
}

/// A refused input's field path with its indices dropped.
fn field_path(given: &str) -> String {
    let path = given.split('=').next().unwrap_or("").trim();
    let mut out = String::new();
    let mut in_index = false;
    for c in path.chars() {
        match c {
            '[' => {
                in_index = true;
                out.push_str("[]");
            }
            ']' => in_index = false,
            _ if in_index => {}
            _ => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrub_drops_values_and_long_numbers() {
        assert_eq!(scrub("field cw=12 at tick 3691 id 999999999"), "field cw=… at tick 3691 id N");
        assert_eq!(field_path("battle.deck0.sp[3].d=26000001"), "battle.deck0.sp[].d");
    }

    #[test]
    fn input_keeps_column_lists_and_paths_only() {
        assert_eq!(input("[SpawnCharacter, SpawnNumber]"), "[SpawnCharacter, SpawnNumber]");
        assert_eq!(input("battle.deck0.sp[3].d=26000001"), "battle.deck0.sp[].d");
        assert_eq!(input("id 123456789"), "id N");
    }
}
