//! Shared setup for the battle/replay tests: the tables, corpus scenarios, and a plan in the
//! scenario_plans.jsonl fixture's shape.
#![allow(dead_code)]

#[path = "../common/mod.rs"]
mod common;

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use crsim_core::battle::replay::replay_scenario::{ReplayScenario, ReplayScenarioRefusal};
use crsim_core::battle::replay::scenario_plan::{Play, ScenarioPlan};
use crsim_core::battle::replay::scenario_shape::ScenarioShape;
use crsim_core::battle::replay::scenario_error::ScenarioError;
use crsim_tables::JNode;
use crsim_tables::battle::data::game_tables::GameTables;
use serde_json::{Map, Value, json};
#[allow(unused_imports)]
pub use common::{corpus, data, fixtures, missing, no_tables, tables_dir};

pub fn tables() -> &'static Arc<GameTables> {
    static TABLES: OnceLock<Arc<GameTables>> = OnceLock::new();
    TABLES.get_or_init(|| Arc::new(GameTables::load(&tables_dir()).expect("tables load")))
}

pub fn fixture_path() -> PathBuf {
    fixtures().join("scenario_plans.jsonl")
}

/// Whether the tables or the corpus are absent, printing the skip line if so.
pub fn no_tables_or_corpus() -> bool {
    no_tables() || missing(&corpus())
}

/// The scenario.json at `rel` under the data root, or `None` (after the skip line) when it or
/// the tables are absent.
pub fn recorded_or_skip(rel: &str) -> Option<Value> {
    let path = data().join(rel);
    if no_tables() || missing(&path) {
        return None;
    }
    Some(serde_json::from_slice(&std::fs::read(&path).expect("scenario.json")).expect("json"))
}

/// A corpus case's scenario.json, by `refs/NAME` or `gen/NAME`.
pub fn scenario(case: &str) -> Value {
    let path = corpus().join(case).join("scenario.json");
    serde_json::from_slice(&std::fs::read(&path).expect("scenario.json")).expect("json")
}

/// The first ref case: a Ladder replay of 16.635.8 with one ability command.
pub const LADDER: &str = "refs/20261128-035744";

/// A Training replay against an NPC.
pub const TRAINING: &str = "refs/20261128-081151";

pub fn translate(scenario: &Value) -> Result<ScenarioPlan, ScenarioError> {
    ReplayScenario::new(tables(), ScenarioShape::Replay).translate(JNode::new(scenario))
}

pub fn survey(scenario: &Value) -> Vec<ReplayScenarioRefusal> {
    ReplayScenario::new(tables(), ScenarioShape::Replay).survey(JNode::new(scenario))
}

/// The refusal's message, panicking on a plan.
pub fn refused(scenario: &Value) -> ScenarioError {
    match translate(scenario) {
        Ok(_) => panic!("translated a scenario it should refuse"),
        Err(e) => e,
    }
}

pub fn at<'v>(scenario: &'v mut Value, pointer: &str) -> &'v mut Value {
    scenario.pointer_mut(pointer).unwrap_or_else(|| panic!("no {pointer}"))
}

/// The plan as scenario_plans.jsonl writes it: records as objects of their components.
pub fn plan_json(plan: &ScenarioPlan) -> Value {
    json!({
        "seed": plan.seed,
        "towers": plan.towers.iter().map(|t| json!({
            "spawnGroup": t.spawn_group, "kingLevel": t.king_level, "level": t.level,
        })).collect::<Vec<_>>(),
        "decks": plan.decks,
        "deckLevels": plan.deck_levels,
        "slotFlags": plan.slot_flags,
        "accounts": plan.accounts,
        "arenas": plan.arenas,
        "playerDataChoices": plan.player_data_choices,
        "plays": plan.plays.iter().map(play_json).collect::<Vec<_>>(),
        "abilities": plan.abilities.iter().map(|a| json!({
            "index": a.index, "givenTick": a.given_tick, "runTick": a.run_tick, "side": a.side,
            "objectId": a.object_id,
        })).collect::<Vec<_>>(),
        "cardLevelMinimum": plan.card_level_minimum,
        "excludedEvolutions": plan.excluded_evolutions,
        "hiddenSide": plan.hidden_side,
    })
}

fn play_json(p: &Play) -> Value {
    json!({
        "index": p.index, "givenTick": p.given_tick, "runTick": p.run_tick, "side": p.side,
        "card": p.card, "level": p.level, "x": p.x, "y": p.y, "item": p.item,
        "repeats": p.repeats.as_ref().map(|r| json!({"id": r.id, "name": r.name})),
        "option": p.option.as_ref().map(|o| json!({
            "index": o.index, "spell": o.spell, "cost": o.cost,
        })),
    })
}

/// Object keys sorted at every level, as scenario_plans.jsonl holds them.
pub fn sorted(value: Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut entries: Vec<(String, Value)> = map.into_iter().collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            Value::Object(entries.into_iter().map(|(k, v)| (k, sorted(v))).collect::<Map<_, _>>())
        }
        Value::Array(items) => Value::Array(items.into_iter().map(sorted).collect()),
        other => other,
    }
}
