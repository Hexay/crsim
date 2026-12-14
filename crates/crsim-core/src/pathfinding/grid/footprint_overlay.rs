//! Builds the per-tick building cost overlay: each occluding routing entity stamps a square box at
//! the building cost and folds its id into its side's hash; the change flags compare the hashes.

use super::cell_grid::CellGrid;
use super::tile_map::CELL_UNITS;
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::math::fixed_math;

const ROUTING_ENTITY_TYPE: i32 = 5;
const SIDES: usize = 2;
const HASH_ROTATION: u32 = 31;
const HASH_ID_OFFSET: i32 = 9;

/// Stamps one box anchored on the cell edge at or after the position. A box leaving the grid on
/// any side stamps nothing and is not recorded (None).
pub fn rasterize(
    grid: &mut CellGrid,
    x: i32,
    y: i32,
    half_width: i32,
    half_height: i32,
    cost: i32,
) -> Option<i32> {
    let width = grid.width;
    let height = grid.height;
    let anchor_x = fixed_math::div(x - 1, CELL_UNITS) * CELL_UNITS + CELL_UNITS;
    let low_x = anchor_x - half_width;
    if low_x < 0 {
        return None;
    }
    let anchor_y = fixed_math::div(y - 1, CELL_UNITS) * CELL_UNITS + CELL_UNITS;
    let low_y = anchor_y - half_height;
    if low_y < 0 {
        return None;
    }
    let high_x = anchor_x + half_width;
    if high_x >= width * CELL_UNITS {
        return None;
    }
    let high_y = anchor_y + half_height;
    if high_y >= height * CELL_UNITS {
        return None;
    }
    let last_col = fixed_math::div(high_x - 1, CELL_UNITS);
    let first_col = low_x / CELL_UNITS;
    let first_row = low_y / CELL_UNITS;
    let last_row = fixed_math::div(high_y - 1, CELL_UNITS);
    let packed = pack_footprint(first_col, last_col, first_row, last_row);
    grid.footprints.push(packed);
    if first_row > last_row || first_col > last_col {
        return Some(packed);
    }
    let overlay = &mut grid.current;
    for row in first_row..=last_row {
        for col in first_col..=last_col {
            let index = (row * width + col) as usize;
            if cost > overlay[index] {
                overlay[index] = cost;
            }
        }
    }
    Some(packed)
}

/// Rebuilds the overlay from the match's entities, which must be in creation order (the per-side
/// hash folds ids in that order). Returns the footprints stamped, in entity order.
pub fn build_overlay(
    grid: &mut CellGrid,
    entities: &[EntityRef],
    world: &impl GridEntities,
) -> Vec<i32> {
    grid.footprints = Vec::new();
    let mut stamped = Vec::new();
    let mut hashes = [0i32; SIDES];
    if grid.dynamic_enabled() == 0 {
        update_flags(grid, hashes);
        return stamped;
    }
    grid.footprint_counter = 0;
    grid.active = 1;
    for &handle in entities {
        let entity = world.grid(handle);
        if entity.entity_type != ROUTING_ENTITY_TYPE {
            continue;
        }
        if !entity.occludes_cells() {
            continue;
        }
        let radius = entity.collision_radius;
        let building_cost = grid.building_cost;
        if let Some(packed) = rasterize(grid, entity.x, entity.y, radius, radius, building_cost) {
            stamped.push(packed);
        }
        // 2v2 sides 2, 3 hash into their team's (world_entity::team); neutral and -1 stay unhashed.
        let side = if entity.side == 2 || entity.side == 3 { entity.side - 2 } else { entity.side };
        if (side as u32) <= (SIDES as u32 - 1) {
            let side = side as usize;
            hashes[side] = hashes[side]
                .rotate_right(HASH_ROTATION)
                .wrapping_add(entity.id)
                .wrapping_add(HASH_ID_OFFSET);
        }
    }
    update_flags(grid, hashes);
    stamped
}

fn update_flags(grid: &mut CellGrid, hashes: [i32; SIDES]) {
    let previous_hashes = grid.hash;
    let mut changed = [0i32; SIDES];
    for side in 0..SIDES {
        changed[side] = if hashes[side] != previous_hashes[side] {
            1
        } else {
            0
        };
    }
    grid.hash = [hashes[0], hashes[1]];
    grid.changed = changed;
}

/// Bytes from the top: first column, last column, first row, last row.
pub fn pack_footprint(first_col: i32, last_col: i32, first_row: i32, last_row: i32) -> i32 {
    (last_col << 16) | (first_col << 24) | (first_row << 8) | last_row
}

pub fn footprint_first_col(packed: i32) -> i32 {
    (((packed as u32) >> 24) as i32) & 0xff
}

pub fn footprint_last_col(packed: i32) -> i32 {
    (((packed as u32) >> 16) as i32) & 0xff
}

pub fn footprint_first_row(packed: i32) -> i32 {
    (((packed as u32) >> 8) as i32) & 0xff
}

pub fn footprint_last_row(packed: i32) -> i32 {
    packed & 0xff
}
