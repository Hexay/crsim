//! Moving a point off water: clamp 250 inside the arena, and if on water take the nearest dry cell
//! centre of the neighbourhood; packs x low, y high (opposite of the endpoint scan).

use super::tile_map::CELL_UNITS;
use super::water_test::WaterTest;
use crate::pathfinding::math::fixed_math;

const EDGE_MARGIN: i32 = 250;
const ROW_SPAN: i32 = 5;
const COLUMN_SCAN_START: i32 = -5500;
const COLUMN_RECENTRE: i32 = 3250;

/// The new position packed as `x | (y << 16)`; still on water when no dry candidate qualified.
pub fn relocate(
    width: i32,
    height: i32,
    x: i32,
    y: i32,
    reference_y: i32,
    water: impl WaterTest,
) -> i32 {
    let clamped_x = x.max(EDGE_MARGIN).min(width * CELL_UNITS - EDGE_MARGIN);
    let clamped_y = y.max(EDGE_MARGIN).min(height * CELL_UNITS - EDGE_MARGIN);
    let start_col = fixed_math::div(clamped_x, CELL_UNITS);
    let start_row = fixed_math::div(clamped_y, CELL_UNITS);
    if (water.water(start_col, start_row) & 1) == 0 {
        return pack(clamped_x, clamped_y);
    }

    let (first_row_offset, last_row_offset) = if reference_y == -1 {
        (-ROW_SPAN, ROW_SPAN)
    } else if clamped_y < reference_y {
        (1, ROW_SPAN)
    } else {
        (
            -ROW_SPAN,
            if clamped_y > reference_y { 0 } else { ROW_SPAN },
        )
    };

    let mut best = i32::MAX;
    let mut best_x = clamped_x;
    let mut best_y = clamped_y;
    for row_offset in first_row_offset..=last_row_offset {
        let candidate_y = row_offset * CELL_UNITS + clamped_y + EDGE_MARGIN;
        if candidate_y < 0 {
            continue;
        }
        let dy = candidate_y - clamped_y;
        let candidate_row = candidate_y / CELL_UNITS;
        for dx in (COLUMN_SCAN_START..0).step_by(CELL_UNITS as usize) {
            let candidate_x = clamped_x + dx + COLUMN_RECENTRE;
            if candidate_x < 0 {
                continue;
            }
            if candidate_x >= width * CELL_UNITS || candidate_y >= height * CELL_UNITS {
                continue;
            }
            if (water.water(candidate_x / CELL_UNITS, candidate_row) & 1) != 0 {
                continue;
            }
            let distance = fixed_math::approx_distance(dx + COLUMN_RECENTRE, dy);
            if distance < best {
                best = distance;
                best_y = candidate_y;
                best_x = candidate_x;
            }
        }
    }
    pack(best_x, best_y)
}

pub fn pack(x: i32, y: i32) -> i32 {
    x | (y << 16)
}

pub fn unpack_x(packed: i32) -> i32 {
    packed & 0xffff
}

/// Arithmetic shift, as the movement code reads it back.
pub fn unpack_y(packed: i32) -> i32 {
    packed >> 16
}
