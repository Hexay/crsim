//! Which road (lane) a world position belongs to: the road id of the nearest road cell, ties to
//! the first in column-major order; with a reference x, the far lane on opposite halves.

use super::tile_lookup::TileLookup;
use super::tile_map::{CELL_UNITS, ROAD_ID_MASK, TileMap};
use crate::pathfinding::math::fixed_math;

/// The road cells in scan order (columns outer, rows inner), three entries a cell: column, row,
/// road id.
pub fn road_cells(width: i32, height: i32, tiles: impl TileLookup) -> Vec<i32> {
    let mut roads = Vec::with_capacity(3 * width.max(0) as usize * height.max(0) as usize);
    for col in 0..width {
        for row in 0..height {
            let road_id = tiles.bits(col, row) & ROAD_ID_MASK;
            if road_id >= 1 {
                roads.push(col);
                roads.push(row);
                roads.push(road_id);
            }
        }
    }
    roads
}

/// Road id of the road cell nearest a cell in squared cell distance, 0 without roads.
pub fn nearest_road(width: i32, height: i32, col: i32, row: i32, tiles: impl TileLookup) -> i32 {
    nearest_road_in(&road_cells(width, height, tiles), col, row)
}

fn nearest_road_in(roads: &[i32], col: i32, row: i32) -> i32 {
    let mut best = 0;
    let mut best_distance = i32::MAX;
    let mut i = 0;
    while i < roads.len() {
        let dx = roads[i] - col;
        let dy = roads[i + 1] - row;
        let distance = dy * dy + dx * dx;
        if distance < best_distance {
            best = roads[i + 2];
            best_distance = distance;
        }
        i += 3;
    }
    best
}

/// The lane on a tile map: the map's width is the halves' source, over its kept road cells.
pub fn lane(map: &TileMap, x: i32, y: i32, reference_x: i32, flag: i32) -> i32 {
    lane_over_roads(map.road_cells(), map.width(), x, y, reference_x, flag)
}

/// The lane over explicit dimensions and a tile lookup; 0 without columns.
#[allow(clippy::too_many_arguments)]
pub fn lane_with_tiles(
    width: i32,
    height: i32,
    half_source: i32,
    x: i32,
    y: i32,
    reference_x: i32,
    flag: i32,
    tiles: impl TileLookup,
) -> i32 {
    if width < 1 {
        return 0;
    }
    lane_over_roads(
        &road_cells(width, height, tiles),
        half_source,
        x,
        y,
        reference_x,
        flag,
    )
}

fn lane_over_roads(
    roads: &[i32],
    half_source: i32,
    x: i32,
    y: i32,
    reference_x: i32,
    flag: i32,
) -> i32 {
    let col = fixed_math::div(x, CELL_UNITS);
    let row = fixed_math::div(y, CELL_UNITS);
    if reference_x == -1 || (flag & 1) != 0 {
        return nearest_road_in(roads, col, row);
    }
    // The position's column is recomputed five units to the right for the halves comparison only.
    let shifted_col = fixed_math::div(x + 5, CELL_UNITS);
    let reference_col = fixed_math::div(reference_x, CELL_UNITS);
    let half = fixed_math::div(half_source, 2);

    let mut nearest_to_position = 0;
    let mut distance_to_position = i32::MAX;
    let mut nearest_to_reference = -1;
    let mut distance_to_reference = i32::MAX;
    let mut opposite_halves = false;

    let mut i = 0;
    while i < roads.len() {
        let scan_col = roads[i];
        let scan_row = roads[i + 1];
        let road_id = roads[i + 2];
        i += 3;
        let dy2 = (scan_row - row) * (scan_row - row);
        let distance_from_reference = dy2 + (scan_col - reference_col) * (scan_col - reference_col);
        let distance_from_position = dy2 + (scan_col - col) * (scan_col - col);
        if distance_from_reference < distance_to_reference {
            nearest_to_reference = road_id;
            distance_to_reference = distance_from_reference;
        }
        // An equal distance still refreshes the halves flag, although it does not take the road.
        let closer = distance_from_position <= distance_to_position;
        if distance_from_position < distance_to_position {
            nearest_to_position = road_id;
            distance_to_position = distance_from_position;
        }
        if closer && !opposite_halves {
            // Once set the flag is never cleared again.
            if reference_x > x {
                opposite_halves = reference_col > half && shifted_col <= half;
            } else if reference_x == x {
                opposite_halves = false;
            } else {
                opposite_halves = reference_col < half && shifted_col >= half;
            }
        }
    }

    if opposite_halves && nearest_to_position == nearest_to_reference {
        if nearest_to_reference == 1 {
            return 2;
        }
        return if nearest_to_reference == 2 {
            1
        } else {
            nearest_to_reference
        };
    }
    nearest_to_position
}
