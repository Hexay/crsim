//! Between "route me from here to there" and the search: validate the start, move an unusable goal
//! to the nearest usable cell of a window around it, and turn both cells into node ids.

use super::cell_cost_lookup::CellCostLookup;
use super::water_test::WaterTest;
use crate::pathfinding::math::fixed_math;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Nodes {
    pub start_node: i32,
    pub goal_node: i32,
}

/// With a flag of zero only the bounds test applies; `water_bit` (optional) is
/// read only when the low flag bit is set and the shortcut is off.
pub fn start_is_valid(
    width: i32,
    height: i32,
    col: i32,
    row: i32,
    flags: i32,
    water_bit: Option<&dyn WaterTest>,
    shortcut: bool,
) -> bool {
    if col < 0 || row < 0 || col >= width || row >= height {
        return false;
    }
    if shortcut {
        return true;
    }
    if (flags & 1) != 0 {
        let Some(water_bit) = water_bit else {
            panic!("water test is null");
        };
        return water_bit.water(col, row) == 0;
    }
    true
}

/// None when there is no route to look for.
#[allow(clippy::too_many_arguments)]
pub fn search_wrapper(
    width: i32,
    height: i32,
    cost: &impl CellCostLookup,
    start_col: i32,
    start_row: i32,
    goal_col: i32,
    goal_row: i32,
    adjust: i32,
) -> Option<Nodes> {
    search_wrapper_with_start(
        width,
        height,
        cost,
        start_col,
        start_row,
        goal_col,
        goal_row,
        adjust,
        start_is_valid(width, height, start_col, start_row, 0, None, false),
    )
}

/// [`search_wrapper`] with the start validity decided by the caller.
#[allow(clippy::too_many_arguments)]
pub fn search_wrapper_with_start(
    width: i32,
    height: i32,
    cost: &impl CellCostLookup,
    start_col: i32,
    start_row: i32,
    goal_col: i32,
    goal_row: i32,
    adjust: i32,
    start_valid: bool,
) -> Option<Nodes> {
    if !start_valid {
        return None;
    }
    let mut col = goal_col;
    let mut row = goal_row;
    if cost.cost(col, row) == -1 && (adjust & 1) != 0 {
        let reach = fixed_math::isqrt(
            (col - start_col) * (col - start_col) + (row - start_row) * (row - start_row),
        );
        let low_col = clip_window_edge(col - reach, width);
        let low_row = clip_window_edge(row - reach, height);
        let high_col = clip_window_edge(col + reach, width);
        let high_row = clip_window_edge(row + reach, height);
        if high_col <= low_col || high_row <= low_row {
            return None;
        }
        let mut best = i32::MAX;
        let mut best_col = -1;
        let mut best_row = -1;
        for scan_row in low_row..high_row {
            for scan_col in low_col..high_col {
                let distance =
                    (scan_col - col) * (scan_col - col) + (scan_row - row) * (scan_row - row);
                if cost.cost(scan_col, scan_row) != -1 && distance < best {
                    best = distance;
                    best_col = scan_col;
                    best_row = scan_row;
                }
            }
        }
        if best_col == -1 {
            return None;
        }
        col = best_col;
        row = best_row;
    }
    if cost.cost(col, row) == -1 {
        return None;
    }
    Some(Nodes {
        start_node: start_row * width + start_col,
        goal_node: row * width + col,
    })
}

/// An edge at or below zero becomes zero, otherwise it is capped at the map's extent.
fn clip_window_edge(edge: i32, extent: i32) -> i32 {
    if edge > 0 { edge.min(extent) } else { 0 }
}
