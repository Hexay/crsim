//! SpatialIndexTest's setUp: six towers (only the kings flagged as crown towers) and one moving
//! unit, indexed in that order over the standard arena.
#![allow(dead_code)]

use crsim_core::pathfinding::grid_entities::{EntityRef, GridArena, GridEntities};
use crsim_core::pathfinding::grid_entity::GridEntity;
use crsim_core::pathfinding::index::spatial_index::{BUCKET_UNITS, SpatialIndex};

pub const ARENA_CELLS_WIDE: i32 = 36;
pub const ARENA_CELLS_HIGH: i32 = 64;

pub struct Setup {
    pub arena: GridArena,
    pub king_top: EntityRef,
    pub princess_top_left: EntityRef,
    pub princess_top_right: EntityRef,
    pub king_bottom: EntityRef,
    pub princess_bottom_left: EntityRef,
    pub princess_bottom_right: EntityRef,
    pub unit: EntityRef,
    pub index: SpatialIndex,
}

fn tower(name: &str, id: i32, side: i32, x: i32, y: i32, crown: bool) -> GridEntity {
    GridEntity {
        name: name.to_string(),
        id,
        side,
        x,
        y,
        collision_radius: if crown { 1400 } else { 1000 },
        crown_tower: crown,
        building: true,
        ..GridEntity::default()
    }
}

pub fn set_up() -> Setup {
    let mut arena = GridArena::default();
    let king_top = arena.push(tower("KingTower_0_0", 1, 0, 9000, 3000, true));
    let princess_top_left = arena.push(tower("PrincessTower_0_1", 2, 0, 3500, 6500, false));
    let princess_top_right = arena.push(tower("PrincessTower_0_2", 3, 0, 14500, 6500, false));
    let king_bottom = arena.push(tower("KingTower_1_0", 4, 1, 9000, 29000, true));
    let princess_bottom_left = arena.push(tower("PrincessTower_1_1", 5, 1, 3500, 25500, false));
    let princess_bottom_right = arena.push(tower("PrincessTower_1_2", 6, 1, 14500, 25500, false));
    let unit = arena.push(GridEntity {
        name: "owner".to_string(),
        id: 7,
        side: 0,
        x: 3500,
        y: 10000,
        collision_radius: 500,
        movement_active: true,
        ..GridEntity::default()
    });
    let mut index = SpatialIndex::new(ARENA_CELLS_WIDE, ARENA_CELLS_HIGH);
    index.rebuild(
        &arena,
        &[
            king_top,
            princess_top_left,
            princess_top_right,
            king_bottom,
            princess_bottom_left,
            princess_bottom_right,
            unit,
        ],
    );
    Setup {
        arena,
        king_top,
        princess_top_left,
        princess_top_right,
        king_bottom,
        princess_bottom_left,
        princess_bottom_right,
        unit,
        index,
    }
}

/// An entity at the centre of one bucket, small enough to be in that bucket alone.
pub fn at_bucket(arena: &mut GridArena, id: i32, cx: i32, cy: i32) -> EntityRef {
    arena.push(GridEntity {
        name: format!("at_{cx}_{cy}"),
        id,
        side: 0,
        x: cx * BUCKET_UNITS + BUCKET_UNITS / 2,
        y: cy * BUCKET_UNITS + BUCKET_UNITS / 2,
        collision_radius: 1,
        ..GridEntity::default()
    })
}

/// An entity on the corner of buckets (4, 4), (4, 5), (5, 4) and (5, 5), reaching into all four.
pub fn on_bucket_corner(arena: &mut GridArena, id: i32) -> EntityRef {
    arena.push(GridEntity {
        name: format!("corner_{id}"),
        id,
        side: id & 1,
        x: 5 * BUCKET_UNITS,
        y: 5 * BUCKET_UNITS,
        collision_radius: 500,
        ..GridEntity::default()
    })
}

pub fn name(arena: &GridArena, entity: EntityRef) -> String {
    arena.grid(entity).name.clone()
}
