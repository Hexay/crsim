//! The smoke run: builds a scenario's battle and steps it into a sink, per tick the
//! observation then the `rng`, `events` and `state` stream lines.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::PathBuf;
use std::sync::Arc;

use serde_json::{Value, json};

use crsim_core::battle::replay::replay_battle;
use crsim_core::battle::unit::world_events::trace_window::TraceWindow;
use crsim_core::battle::replay::replay_scenario::ReplayScenario;
use crsim_core::battle::replay::scenario_plan::ScenarioPlan;
use crsim_core::battle::replay::scenario_shape::ScenarioShape;
use crsim_core::battle::unit::standard1v1_battle::Standard1v1Battle;
use crsim_tables::Refusal;
use crsim_tables::battle::data::game_tables::GameTables;
use crsim_tables::jnode::JNode;

use crate::sink::Sink;
use crate::smoke;
use crate::state::EntityStates;

pub struct Options {
    pub ticks: i32,
    pub streams: Vec<String>,
    /// Queue no command: the battle runs idle (the horizon check).
    pub idle: bool,
    /// `--trace FROM..TO`: the libg-keyed trace of those ticks' steps, as JSONL into the path.
    pub trace: Option<(i32, i32, PathBuf)>,
}

/// The run's summary as Dump prints it, or the refusal or error that stopped it.
pub fn run(
    scenario: &Value,
    tables: &Arc<GameTables>,
    shape: ScenarioShape,
    options: &Options,
    sink: &mut Sink,
) -> Result<Value, String> {
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        run_battle(scenario, tables, shape, options, sink)
    }));
    match caught {
        Ok(result) => result,
        Err(payload) => Err(match payload.downcast::<Refusal>() {
            Ok(refusal) => format!("refused: {}", refusal.message()),
            Err(payload) => match payload.downcast::<String>() {
                Ok(message) => format!("panicked: {message}"),
                Err(payload) => match payload.downcast::<&str>() {
                    Ok(message) => format!("panicked: {message}"),
                    Err(_) => "panicked".into(),
                },
            },
        }),
    }
}

fn run_battle(
    scenario: &Value,
    tables: &Arc<GameTables>,
    shape: ScenarioShape,
    options: &Options,
    sink: &mut Sink,
) -> Result<Value, String> {
    let wants = |s: &str| options.streams.iter().any(|w| w == s);
    let plan = translate(scenario, tables, shape)?;
    if plan.best_of.is_some() {
        if options.idle || wants("events") || wants("state") || wants("hidden") {
            return Err("refused: a best-of match runs with the rng stream alone".into());
        }
        return crate::best_of::smoke(&plan, tables, options.ticks, wants("rng"), sink);
    }
    let mut battle = battle_of(&plan, tables, options.idle)?;
    if wants("events") {
        battle.world.events.listen();
    }
    let io = |e: std::io::Error| e.to_string();
    let (mut executed, mut checked, mut draws, mut event_count) = (0, 0, 0, 0);
    let mut states = EntityStates::default();
    let mut trace_file = match &options.trace {
        Some((_, _, path)) => Some(BufWriter::new(File::create(path).map_err(io)?)),
        None => None,
    };
    let mut tracer = options.trace.as_ref().zip(trace_file.as_mut()).map(|((from, to, _), f)| {
        TraceWindow::new(*from, *to, f as &mut dyn Write)
    });
    loop {
        let tick = battle.battle.tick();
        if tick != executed {
            let draft = if plan.draft_ticks > 0 { format!(", draft {}", plan.draft_ticks) } else { String::new() };
            return Err(format!("tick {tick} after {executed} steps{draft}"));
        }
        sink.observation(smoke::observe(&battle)).map_err(io)?;
        let drawn = battle.world.random.drain_draws();
        draws += drawn.len();
        if let Some(t) = tracer.as_mut() {
            t.flush(&mut battle.world, tick - 1, &drawn).map_err(io)?;
            t.arm(&mut battle.world, tick);
        }
        if wants("rng") {
            sink.stream("rng", tick, "draws", smoke::draws(&drawn)).map_err(io)?;
        }
        if wants("events") {
            let heard = battle.world.events.drain();
            event_count += heard.len();
            sink.stream("events", tick, "events", smoke::events(&heard)).map_err(io)?;
        }
        if wants("state") {
            sink.stream("state", tick, "entities", states.entities(&mut battle.world)).map_err(io)?;
        }
        if wants("hidden") {
            sink.stream("hidden", tick, "entities", crate::hidden::entities(&battle.world)).map_err(io)?;
        }
        if executed >= options.ticks {
            break;
        }
        if let Some(t) = tracer.as_mut() {
            // A refusal unwinds out of the step: write the calls it made first, they lead up to it.
            let stepped = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| battle.step()));
            if let Err(payload) = stepped {
                let drawn = battle.world.random.drain_draws();
                t.flush(&mut battle.world, tick, &drawn).map_err(io)?;
                std::panic::resume_unwind(payload);
            }
        } else {
            battle.step();
        }
        executed += 1;
        checked = replay_battle::check_items(&battle, &plan, checked)
            .map_err(|e| format!("refused: {}", e.refusal().message()))?;
    }
    let stopped = battle.is_over();
    let winner = battle.ladder().expect("a match").winner();
    Ok(json!({
        "status": "completed",
        "executed_ticks": executed,
        "observations": sink.observation_count(),
        "trace_sha256": sink.observation_sha256(),
        "draws": draws,
        "events": event_count,
        "stopped": stopped,
        "winner": winner,
    }))
}

/// The scenario's plan and battle as Dump builds them, the draw log kept from the first draw.
pub fn build(
    scenario: &Value,
    tables: &Arc<GameTables>,
    shape: ScenarioShape,
    idle: bool,
) -> Result<(Standard1v1Battle, ScenarioPlan), String> {
    let plan = translate(scenario, tables, shape)?;
    Ok((battle_of(&plan, tables, idle)?, plan))
}

fn translate(scenario: &Value, tables: &Arc<GameTables>, shape: ScenarioShape) -> Result<ScenarioPlan, String> {
    ReplayScenario::new(tables, shape)
        .translate(JNode::new(scenario))
        .map_err(|e| format!("refused: {}", e.into_refusal().message()))
}

fn battle_of(plan: &ScenarioPlan, tables: &Arc<GameTables>, idle: bool) -> Result<Standard1v1Battle, String> {
    let mut battle = replay_battle::arena(tables, plan).map_err(refused)?;
    battle.world.random.keep_draws();
    // Natives play crafted commands as libg does; walk tools (crsim-outcome, labels) keep the check.
    battle.world.augment_plays_checked = false;
    replay_battle::start_match(&mut battle, plan).map_err(refused)?;
    if !idle {
        replay_battle::queue_commands(&mut battle, plan, 0).map_err(refused)?;
    }
    Ok(battle)
}

fn refused(failure: crsim_core::battle::data::failure::Failure) -> String {
    format!("refused: {}", failure.message())
}
