//! Two 1-or-0 cell questions: the overlay test (cell coordinates, overlay only) and the standing
//! test (world coordinates, static map only).

use super::cell_grid::CellGrid;
use super::tile_map::{BLOCKED_BIT, CELL_UNITS, NOT_PLACEABLE_BIT, WATER_BIT};

const STANDING_REJECT_BITS: i32 = NOT_PLACEABLE_BIT | BLOCKED_BIT;

/// 1 when the current overlay has reached the building cost at the cell; 0 off the grid.
pub fn overlay_blocks(grid: &CellGrid, col: i32, row: i32) -> i32 {
    if col < 0 || row < 0 {
        return 0;
    }
    if grid.dynamic_enabled() == 0 {
        return 0;
    }
    if col >= grid.width || row >= grid.height {
        return 0;
    }
    let value = grid.current[(grid.width * row + col) as usize];
    if value >= grid.building_cost { 1 } else { 0 }
}

/// 1 when a unit may not stand at the world position: off the arena, not placeable, blocked or
/// water. The overlay plays no part.
pub fn cell_blocked(grid: &CellGrid, world_x: i32, world_y: i32) -> i32 {
    if world_x < 0 || world_y < 0 {
        return 1;
    }
    if grid.width * CELL_UNITS <= world_x || grid.height * CELL_UNITS <= world_y {
        return 1;
    }
    let col = world_x / CELL_UNITS;
    let row = world_y / CELL_UNITS;
    let bits = grid.tiles(col, row);
    if (bits & STANDING_REJECT_BITS) != 0 {
        return 1;
    }
    if (bits & WATER_BIT) != 0 { 1 } else { 0 }
}
