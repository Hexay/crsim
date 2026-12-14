//! Shared setup for the 2v2 (TvT) slice B arena tests: 123411's arena and match at tick 0.
#![allow(dead_code)]

#[path = "../common/mod.rs"]
mod common;

use std::sync::{Arc, OnceLock};

use crsim_core::battle::data::failure::{Built, Failure};
use crsim_core::battle::unit::battle_world::BattleWorld;
use crsim_core::battle::unit::standard1v1_battle::{Standard1v1Battle, Towers};
use crsim_core::battle::unit::world_entity;
use crsim_core::pathfinding::grid_entities::EntityRef;
use crsim_tables::battle::data::game_tables::GameTables;
#[allow(unused_imports)]
pub use common::{data, missing, no_tables};

pub const SPAWN_GROUP: &str = "King_PrincessTowers2v2";
pub const STEM: &str = "20261128-123411";
/// 123411's decks (server replay deck0..3, by row name).
const DECKS: [[&str; 8]; 4] = [
    ["GoblinCage", "Arrows", "Goblins", "Giant", "MiniPekka", "Knight", "Minions", "Archer"],
    ["Fireball", "Arrows", "MiniPekka", "Musketeer", "Archer", "Minions", "GoblinHut", "Giant"],
    ["GoblinCage", "SpearGoblins", "MiniPekka", "Fireball", "Arrows", "GoblinHut", "Musketeer", "Knight"],
    ["Knight", "Archer", "Minions", "Arrows", "Fireball", "Giant", "MiniPekka", "Musketeer"],
];
pub const PRIMARY_KING: [i32; 2] = [5000000, 5000002];
pub const PARTNER_KING: [i32; 2] = [5000004, 5000006];

pub fn tables() -> &'static Arc<GameTables> {
    static TABLES: OnceLock<Arc<GameTables>> = OnceLock::new();
    TABLES.get_or_init(|| Arc::new(GameTables::load(&common::tables_dir()).expect("tables load")))
}

pub fn towers(king_levels: [i32; 4]) -> Vec<Towers> {
    king_levels
        .iter()
        .map(|&king_level| Towers { spawn_group: SPAWN_GROUP.to_owned(), king_level, level: 11 })
        .collect()
}

pub fn arena(king_levels: [i32; 4]) -> Built<Standard1v1Battle> {
    Standard1v1Battle::new(tables(), &towers(king_levels), true)
}

/// 123411's battle at tick 0: the arena under TeamVsTeam with its four decks.
pub fn battle() -> Standard1v1Battle {
    let mut battle = arena([11; 4]).expect("the 2v2 arena");
    let decks: Vec<Vec<String>> = DECKS.iter().map(|d| d.iter().map(|c| c.to_string()).collect()).collect();
    battle
        .start_ladder_match_in_mode(&decks, &[0; 4], &vec![vec![0; 8]; 4], &vec![Vec::new(); 4], "TeamVsTeam")
        .expect("the 2v2 match");
    battle
}

pub fn refusal(built: Built<Standard1v1Battle>) -> String {
    match built {
        Err(Failure::Unsupported(refusal)) => refusal.to_string(),
        Err(other) => panic!("not a refusal: {other}"),
        Ok(_) => panic!("built"),
    }
}

pub fn by_id(world: &BattleWorld, id: i32) -> EntityRef {
    *world.holder.entities().iter().find(|&&e| world.base_id(e) == id).expect("a listed entity")
}

pub fn hp(world: &BattleWorld, id: i32) -> i32 {
    world.we(by_id(world, id)).hit_points.as_ref().expect("hit points").hit_points
}

pub fn step(battle: &mut Standard1v1Battle, ticks: i32) {
    for _ in 0..ticks {
        battle.step();
    }
}

pub fn kill(w: &mut BattleWorld, id: i32) {
    let entity = by_id(w, id);
    assert!(world_entity::take_damage(w, entity, 1_000_000, 0, 0, 0).died);
    world_entity::die(w, entity, None);
}

pub fn inactive(battle: &Standard1v1Battle, id: i32) -> bool {
    battle.world.tower(by_id(&battle.world, id)).is_inactive()
}
