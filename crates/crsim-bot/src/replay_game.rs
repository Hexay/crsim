//! A bot's `Game` rebuilt from the game's own replay document: crsim's conformance path
//! (translate → idle → queue_commands) stepped to a tick.

use std::sync::Arc;

use crsim_core::battle::replay::replay_battle;
use crsim_core::battle::replay::replay_scenario::ReplayScenario;
use crsim_core::battle::replay::scenario_plan::ScenarioPlan;
use crsim_core::battle::replay::scenario_shape::ScenarioShape;
use crsim_core::battle::unit::standard1v1_battle::Standard1v1Battle;
use crsim_tables::battle::data::game_tables::GameTables;
use crsim_tables::jnode::JNode;
use serde_json::Value;

use crate::game::Game;

/// Decoded `sel.pd` fields.
pub fn pd_deck_index(pd: i64) -> i64 {
    ((pd >> 22) & 0x3F) - 1
}

pub fn pd_level(pd: i64) -> i64 {
    (pd >> 10) & 0x7F
}

/// The deck slot's flags (evolution 1, hero 2): a deck entry's `el`.
pub fn pd_slot_flags(pd: i64) -> i64 {
    (pd >> 19) & 0x7
}

/// The avatar index whose account sent `cmd`, or None. An absent `accountID.hi` is 0 (account words below 2^32).
pub fn sender(doc: &Value, cmd: &Value) -> Option<usize> {
    let c = &cmd["c"];
    let word = |v: &Value| v.as_i64().unwrap_or(0);
    (0..2).find(|i| {
        let a = &doc["battle"][format!("avatar{i}")];
        word(&a["accountID.hi"]) == word(&c["idHi"]) && a["accountID.lo"].as_i64() == c["idLo"].as_i64()
    })
}

/// The battle the document describes, its known commands queued, stepped to `tick` or its end.
pub fn shadow(tables: &Arc<GameTables>, doc: &Value, tick: i32) -> Result<Standard1v1Battle, String> {
    shadow_planned(tables, doc, tick).map(|(battle, _)| battle)
}

/// `shadow` as a bot's `Game`: play levels from the plan's decks, each side's played deck indices from its plays.
/// Queued plays (pending, not yet run) count as revealed: determinizing must not re-deal their cards.
pub fn shadow_game(tables: &Arc<GameTables>, doc: &Value, tick: i32) -> Result<Game, String> {
    let (battle, plan) = shadow_planned(tables, doc, tick)?;
    Ok(wrap_plan(battle, &plan))
}

/// The replay's game at tick 0 with all its plays queued, and the plan: for stepping through a replay.
pub fn replay_start(tables: &Arc<GameTables>, doc: &Value) -> Result<(Game, ScenarioPlan), String> {
    let (battle, plan) = shadow_planned(tables, doc, 0)?;
    let game = wrap_plan(battle, &plan);
    Ok((game, plan))
}

fn wrap_plan(battle: Standard1v1Battle, plan: &ScenarioPlan) -> Game {
    let levels = [plan.deck_levels[0].clone(), plan.deck_levels[1].clone()];
    let mut played = [Vec::new(), Vec::new()];
    let mut plays: Vec<_> = plan.plays.iter().collect();
    plays.sort_by_key(|p| p.run_tick);
    for p in plays {
        played[p.side as usize].push(pd_deck_index(p.item as i64) as i32);
    }
    Game::wrap(battle, levels, played)
}

fn shadow_planned(tables: &Arc<GameTables>, doc: &Value, tick: i32) -> Result<(Standard1v1Battle, ScenarioPlan), String> {
    let plan = ReplayScenario::new(tables, ScenarioShape::Replay)
        .translate(JNode::new(doc))
        .map_err(|e| format!("refused: {}", e.into_refusal().message()))?;
    let mut battle = replay_battle::idle(tables, &plan).map_err(|e| format!("refused: {}", e.message()))?;
    battle.world.random.stop_draws();
    replay_battle::queue_commands(&mut battle, &plan, 0).map_err(|e| format!("refused: {}", e.message()))?;
    while battle.battle.tick() < tick && !battle.is_over() {
        battle.step();
    }
    Ok((battle, plan))
}
