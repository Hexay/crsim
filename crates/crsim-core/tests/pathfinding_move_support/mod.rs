//! Shared setup for the pass tests of pathfinding/move: the tag bits, the standard grid and the
//! avoidance handler fixture.
#![allow(dead_code)]

#[path = "../common/mod.rs"]
mod common;

use std::sync::{Arc, OnceLock};

use crsim_core::pathfinding::entity_flags::EntityFlags;
use crsim_core::pathfinding::grid::cell_grid::CellGrid;
use crsim_core::pathfinding::grid::pathfinding_globals::PATHFINDING_BUILDING_COST;
use crsim_core::pathfinding::grid::tile_map::TileMap;
use crsim_core::pathfinding::grid_entities::{EntityRef, GridArena};
use crsim_core::pathfinding::grid_entity::GridEntity;
use crsim_core::pathfinding::grid_entity_state as states;
use crsim_core::pathfinding::r#move::avoidance_handler;
use crsim_core::pathfinding::r#move::movement_chain::MovementChain;
use crsim_core::pathfinding::r#move::movement_config::MovementConfig;
use crsim_core::pathfinding::r#move::movement_globals::MovementGlobals;
use crsim_core::pathfinding::r#move::movement_state::MovementState;
use crsim_tables::battle::data::game_tables::GameTables;

use super::stub::StubMovementQueries;
#[allow(unused_imports)]
pub use common::no_tables;

/// The tag bits of the game tables.
pub fn bits() -> &'static EntityFlags {
    static BITS: OnceLock<&'static EntityFlags> = OnceLock::new();
    BITS.get_or_init(|| {
        EntityFlags::of(&GameTables::load(&common::tables_dir()).expect("tables load"))
    })
}

/// The standard 1v1 tile map's grid, buildings blocking at PATHFINDING_BUILDING_COST.
pub fn standard_grid() -> CellGrid {
    CellGrid::new(
        Arc::new(TileMap::standard_1v1().clone()),
        true,
        PATHFINDING_BUILDING_COST,
    )
}

pub const WIDTH: i32 = 36;

/// The avoidance fixture's next node: column 7, row 21, centred on (3750, 10750).
pub const NEXT_NODE: i32 = 21 * WIDTH + 7;

/// The avoidance fixture's goal: farther down the same column.
pub const GOAL_NODE: i32 = 40 * WIDTH + 7;

/// The avoidance fixture: a unit at (3500, 10000) facing (0, 256), radius 500, mass 3.
pub struct Avoid {
    pub arena: GridArena,
    pub owner: EntityRef,
    pub component: MovementState,
    pub queries: StubMovementQueries,
}

impl Avoid {
    pub fn new() -> Self {
        let mut arena = GridArena::default();
        let owner = arena.push(GridEntity {
            flag_bits: bits(),
            id: 1,
            x: 3500,
            y: 10000,
            dir_x: 0,
            dir_y: 256,
            collision_radius: 500,
            mass: 3,
            state: states::MOVING,
            movement_active: true,
            ..GridEntity::default()
        });
        Avoid {
            arena,
            owner,
            component: MovementState::for_side(0, 3500, 10000),
            queries: StubMovementQueries::default(),
        }
    }

    pub fn obstacle(&mut self, id: i32, x: i32, y: i32) -> EntityRef {
        self.arena.push(obstacle_entity(id, x, y))
    }

    pub fn mover(&mut self, id: i32, x: i32, y: i32, dir: (i32, i32), state: i32) -> EntityRef {
        self.arena.push(GridEntity {
            movement_active: true,
            dir_x: dir.0,
            dir_y: dir.1,
            state,
            ..obstacle_entity(id, x, y)
        })
    }

    pub fn entity(&mut self, e: EntityRef) -> &mut GridEntity {
        &mut self.arena.entities[e.index()]
    }

    pub fn run(&mut self, others: &[EntityRef]) {
        let grid = standard_grid();
        let config = MovementConfig::for_ground_unit();
        let globals = MovementGlobals::for_standard_arena(WIDTH);
        let mut chain = MovementChain::with_others(&grid, &config, &globals, None, others.to_vec());
        avoidance_handler::avoidance(
            &mut self.component,
            &self.arena,
            self.owner,
            others,
            &mut self.queries,
            &mut chain,
        );
    }

    pub fn route(&self) -> Vec<i32> {
        self.component.route.to_array()
    }

    pub fn blend(&self) -> i32 {
        self.component.avoidance_blend
    }
}

fn obstacle_entity(id: i32, x: i32, y: i32) -> GridEntity {
    GridEntity {
        flag_bits: bits(),
        id,
        x,
        y,
        collision_radius: 500,
        mass: 3,
        movement_active: false,
        targetable: 1,
        ..GridEntity::default()
    }
}
