//! crsim-decks --tables DIR --out DECKS.jsonl [--jobs 4] REPLAY_OR_DIR...
//! One line per replay: its decks as the scenario plan builds them (drafted decks included, no battle run) and
//! each side's augment selection indices: `{"id", "decks": [[card..]..], "augments": [[index..]..]}`, or
//! `{"id", "refused": message}`. For a census of the decks and modes a replay set needs. Prints no player identity.

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use serde_json::{Value, json};

use crsim_core::battle::replay::replay_scenario::ReplayScenario;
use crsim_core::battle::replay::scenario_shape::ScenarioShape;
use crsim_label::files::{pool, read_replay, replay_files, replay_id};
use crsim_tables::Refusal;
use crsim_tables::battle::data::game_tables::GameTables;
use crsim_tables::jnode::JNode;

const USAGE: &str = "usage: crsim-decks --tables DIR --out DECKS.jsonl [--jobs N] REPLAY_OR_DIR...";

fn main() -> ExitCode {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if info.payload().downcast_ref::<Refusal>().is_none() {
            default_hook(info);
        }
    }));
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("crsim-decks: {e}");
            ExitCode::from(2)
        }
    }
}

fn decks(id: &str, scenario: &Value, tables: &Arc<GameTables>) -> Value {
    let translated = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        ReplayScenario::new(tables, ScenarioShape::Replay).translate(JNode::new(scenario))
    }));
    match translated {
        Ok(Ok(plan)) => {
            let mut augments = vec![Vec::new(); plan.decks.len()];
            for s in &plan.augment_selections {
                if let Some(side) = augments.get_mut(s.side as usize) {
                    side.push(s.index);
                }
            }
            json!({"id": id, "decks": plan.decks, "augments": augments})
        }
        Ok(Err(e)) => json!({"id": id, "refused": e.into_refusal().message()}),
        Err(payload) => json!({"id": id, "refused": payload.downcast::<Refusal>()
            .map_or("panicked".to_owned(), |r| r.message().to_owned())}),
    }
}

fn run() -> Result<(), String> {
    let (mut tables, mut out, mut jobs, mut inputs) = (None, None, 4usize, Vec::new());
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--tables" => tables = args.next().map(PathBuf::from),
            "--out" => out = args.next().map(PathBuf::from),
            "--jobs" => jobs = args.next().and_then(|j| j.parse().ok()).ok_or(USAGE)?,
            "-h" | "--help" => return Err(USAGE.into()),
            other => inputs.push(PathBuf::from(other)),
        }
    }
    let (tables, out) = (tables.ok_or(USAGE)?, out.ok_or(USAGE)?);
    let tables = Arc::new(GameTables::load(&tables).map_err(|e| format!("{e:?}"))?);
    let todo = replay_files(&inputs)?;
    let mut sink = std::fs::File::create(&out).map_err(|e| e.to_string())?;
    pool(
        &todo,
        jobs,
        |path| match read_replay(path) {
            Ok(scenario) => decks(&replay_id(path), &scenario, &tables),
            Err(e) => json!({"id": replay_id(path), "refused": e}),
        },
        |line| {
            let _ = writeln!(sink, "{line}");
        },
    );
    sink.flush().map_err(|e| e.to_string())
}
