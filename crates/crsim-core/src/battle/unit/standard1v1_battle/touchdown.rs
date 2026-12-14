// Native-derived.
//! The 1v1 Touchdown arena: tilemap_touchdown's empty cells and its Layout's DummyKingTower a side, nothing else.

use std::sync::Arc;

use crsim_tables::battle::data::game_tables::GameTables;

use crate::battle::battle::Battle;
use crate::battle::battle_mode::BattleMode;
use crate::battle::data::failure::{Built, check_argument};
use crate::battle::entity_holder;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::tower_entity;
use crate::pathfinding::grid::tile_map::{CELL_UNITS, TileMap};
use crate::pathfinding::grid_entities::EntityRef;

use super::{PlayBook, Standard1v1Battle, Towers};

const GAME_MODES: &str = "game_modes";
pub const TARGET_TOUCHDOWNS: &str = "TargetTouchdowns";
const DUMMY_KING: &str = "DummyKingTower";
/// tilemap_touchdown.csv's Layout: the DummyKingTower cells, side 0 then side 1.
const DUMMY_KING_CELLS: [(i32, i32); 2] = [(18, 6), (18, 58)];
/// tilemap_touchdown_2v2.csv's Layout, sides 0..3 (its cells are tilemap_touchdown's).
const DUMMY_KING_CELLS_2V2: [(i32, i32); 4] = [(22, 6), (22, 58), (14, 6), (14, 58)];

/// Whether `game_mode` is a Touchdown row (libg isTouchdown: TargetTouchdowns != 0).
pub fn is_touchdown(tables: &GameTables, game_mode: &str) -> Built<bool> {
    Ok(tables.table(GAME_MODES)?.row(game_mode)?.int_value(TARGET_TOUCHDOWNS)? != 0)
}

impl Standard1v1Battle {
    /// The Touchdown battle: each side's DummyKingTower (no hit points) at its Layout cell, ids 5000000 on.
    pub fn touchdown(tables: &Arc<GameTables>, sides: &[Towers]) -> Built<Self> {
        let cells: &[(i32, i32)] = if sides.len() == 4 { &DUMMY_KING_CELLS_2V2 } else { &DUMMY_KING_CELLS };
        check_argument(sides.len() == cells.len(), || format!("a Touchdown battle of two or four sides, got {}", sides.len()))?;
        let mut world = BattleWorld::new(TileMap::touchdown());
        world.load(tables)?;
        for (side, &(col, row)) in cells.iter().enumerate() {
            let data = world.records().unit(DUMMY_KING)?;
            let me = EntityRef(u32::try_from(world.slots.len()).expect("arena below u32::MAX"));
            let name = format!("{DUMMY_KING}_{side}_0");
            let level = sides[side].king_level;
            let entity =
                tower_entity::construct(&mut world, me, data, name, side as i32, col * CELL_UNITS, row * CELL_UNITS, level)?;
            entity_holder::add(&mut world, entity);
        }
        entity_holder::cleanup(&mut world);
        Ok(Standard1v1Battle {
            world,
            battle: Battle::new(BattleMode::Endless),
            towers: sides.to_vec(),
            book: PlayBook::default(),
        })
    }
}
