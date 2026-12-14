//! Plays every 17.456 native and sweep scenario strictly on 17.456.261206, for the audits of what a
//! battle reaches (strict_17456_audit.rs).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crsim_core::battle::data::game_versions;
use crsim_core::battle::refusal::catch_refusal;
use crsim_core::battle::replay::best_of_run::{BestOfRun, Driven};
use crsim_core::battle::replay::replay_battle;
use crsim_core::battle::replay::replay_scenario::ReplayScenario;
use crsim_core::battle::replay::scenario_shape::ScenarioShape;
use crsim_core::battle::unit::standard1v1_battle::Standard1v1Battle;
use crsim_tables::battle::data::game_tables::GameTables;
use crsim_tables::jnode::JNode;
use serde_json::Value;

use crate::common;

const MAX_TICKS: i32 = 4000;
const THREADS: usize = 4;

pub fn tables(version: &str) -> Option<Arc<GameTables>> {
    common::tables(None, version)
}

pub fn tables_17() -> Option<Arc<GameTables>> {
    tables(game_versions::DATA_17_456_261206)
}

/// The 17.456 native and sweep scenarios under the data dir; empty without them.
pub fn scenarios() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for dir in ["references/17.456.261206/battles", "crsim-corpus/17.456-sweep"] {
        let Ok(entries) = std::fs::read_dir(common::data_dir().join(dir)) else { continue };
        let mut cases: Vec<PathBuf> = entries.flatten().map(|e| e.path().join("scenario.json")).collect();
        cases.retain(|p| p.exists());
        cases.sort();
        out.extend(cases);
    }
    out
}

/// Plays one scenario until it ends or refuses; `tick` sees the battle after every step.
fn play(scenario: &Path, tables: &Arc<GameTables>, tick: &(impl Fn(&mut Standard1v1Battle) + Sync)) {
    let doc: Value = serde_json::from_slice(&std::fs::read(scenario).expect("scenario")).expect("JSON");
    let Ok(plan) = ReplayScenario::new(tables, ScenarioShape::Replay).translate(JNode::new(&doc)) else {
        return;
    };
    if plan.best_of.is_some() {
        let _ = catch_refusal(|| -> Option<()> {
            let mut run = BestOfRun::new(tables, &plan, false).ok()?;
            tick(&mut run.battle);
            while run.steps() < MAX_TICKS && !matches!(run.drive().ok()?, Driven::Over) {
                tick(&mut run.battle);
            }
            Some(())
        });
        return;
    }
    let _ = catch_refusal(|| -> Option<()> {
        let mut battle = Standard1v1Battle::new(tables, &plan.raised_towers(), true).ok()?;
        tick(&mut battle);
        replay_battle::start_match(&mut battle, &plan).ok()?;
        replay_battle::queue_commands(&mut battle, &plan, 0).ok()?;
        while battle.battle.tick() < MAX_TICKS && !battle.is_over() {
            battle.step();
            tick(&mut battle);
        }
        Some(())
    });
}

/// Plays every scenario on `THREADS` threads; `tick` runs after setup and after every step.
pub fn play_all(cases: &[PathBuf], tables: &Arc<GameTables>, tick: impl Fn(&mut Standard1v1Battle) + Sync) {
    let chunks: Vec<&[PathBuf]> = cases.chunks(cases.len().div_ceil(THREADS)).collect();
    std::thread::scope(|s| {
        for chunk in chunks {
            let tick = &tick;
            s.spawn(move || chunk.iter().for_each(|p| play(p, tables, tick)));
        }
    });
}
