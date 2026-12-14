//! The children deaths, spawners, morphs, warps and clones make; held by the world as `w.spawns`.
//! Split: morphs.rs, riders.rs, deaths.rs, death_rows.rs, warps.rs,
//! spawning.rs, area_spawns.rs, placement.rs, clones.rs.

mod area_spawns;
mod clones;
mod death_rows;
mod deaths;
mod morphs;
mod placement;
mod riders;
mod spawning;
mod warps;

use std::collections::BTreeMap;

pub use area_spawns::*;
pub use clones::*;
pub use death_rows::*;
pub use deaths::*;
pub use morphs::*;
pub use placement::*;
pub use riders::*;
pub use spawning::*;
pub use warps::*;

use crate::battle::spawn::{spawn_passable, spawn_placement};
use crate::battle::unit::battle_world::BattleWorld;

pub const WARP_BLOCKED_CELL: i32 = 0x10;
pub const WARP_SEARCH_ROWS: i32 = 4;
pub const BESIDE_BUILDING_SEARCH: i32 = 2000;
pub const BESIDE_BUILDING_GAP: i32 = 500;
pub const PLACEMENT_ROWS: i32 = 9;

#[derive(Clone, Debug, Default)]
pub struct CharacterSpawns {
    pub spawn_counts: BTreeMap<String, i32>,
    pub clone_counts: BTreeMap<String, i32>,
    pub characters_made: i32,
}

/// `spawnCounts.merge(name, 1, Integer::sum) - 1`: how many children the source made before.
pub(super) fn next_spawn(w: &mut BattleWorld, name: &str) -> i32 {
    let count = w.spawns.spawn_counts.entry(name.to_owned()).or_insert(0);
    *count += 1;
    *count - 1
}

/// Where a Count 2 spawn puts a child of `radius`: `reach` in front, turned until passable; none passes, on
/// the point itself (as recorded battles show), not position_turn's x + 1.
pub fn in_front(w: &BattleWorld, x: i32, y: i32, side: i32, radius: i32, reach: i32) -> (i32, i32) {
    let width = w.tile_map.width_units();
    let at = spawn_placement::position_reach(x, y, 0, 2, false, 0, reach, side & 1, width, &standing(w, radius));
    if at == [x + 1, y] { (x, y) } else { (at[0], at[1]) }
}

/// A closure `(px, py)` -> `SpawnPassable.passable` over the world's tile map at `radius`.
pub(super) fn standing(w: &BattleWorld, radius: i32) -> impl Fn(i32, i32) -> bool + use<> {
    let map = w.tile_map;
    move |px, py| spawn_passable::passable(map, px, py, radius)
}
