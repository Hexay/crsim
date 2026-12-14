//! Whether a spawned child can stand at a point.

use crate::pathfinding::grid::tile_map::{CELL_UNITS, TileMap, WATER_BIT};

/// The flag word of one cell, by column and row.
pub trait CellFlags {
    fn flags(&self, column: i32, row: i32) -> i32;
}

impl<F: Fn(i32, i32) -> i32> CellFlags for F {
    fn flags(&self, column: i32, row: i32) -> i32 {
        self(column, row)
    }
}

pub fn passable(map: &TileMap, x: i32, y: i32, collision_radius: i32) -> bool {
    passable_cells(map.width(), map.height(), &|c, r| map.bits(c, r), x, y, collision_radius)
}

pub fn passable_cells(
    width: i32,
    height: i32,
    cells: &impl CellFlags,
    x: i32,
    y: i32,
    collision_radius: i32,
) -> bool {
    let r = if collision_radius < 1 { collision_radius } else { 1 };
    let low_x = x - r;
    let low_y = y - r;
    if low_x < 0 || low_y < 0 {
        return false;
    }
    let high_x = r + x;
    if high_x >= width * CELL_UNITS {
        return false;
    }
    let high_y = r + y;
    if high_y >= height * CELL_UNITS {
        return false;
    }
    let first_column = low_x / CELL_UNITS;
    let last_column = (high_x - 1) / CELL_UNITS;
    if first_column > last_column {
        return true;
    }
    let first_row = low_y / CELL_UNITS;
    let last_row = (high_y - 1) / CELL_UNITS;
    if first_row > last_row {
        return true;
    }
    for column in first_column..=last_column {
        for row in first_row..=last_row {
            if width <= column || height <= row {
                return false;
            }
            if (cells.flags(column, row) & WATER_BIT) != 0 {
                return false;
            }
        }
    }
    true
}
