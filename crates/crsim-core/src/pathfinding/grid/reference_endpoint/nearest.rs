//! `select_endpoint` for routing's own arguments (every cell accepted, no visitor), asking only cells that
//! can win: per row the in-range columns by bisection, then outward from the unit's column.

use super::super::cell_predicate::CellPredicate;
use super::super::target_distance_squared::TargetDistanceSquared;
use super::super::tile_map::CELL_UNITS;
use super::{RANK_AVOIDED, RANK_PLAIN};

/// `select_endpoint` with `every_cell_in_bounds` and no visitor, given the target's world x. The scan's answer
/// is the first cell in scan order of those with the best (rank, distance); this finds the same cell. Needs the
/// target distance to grow with |centre x − target_x| along a row, as `squared_distance` does.
#[allow(clippy::too_many_arguments)]
pub fn select_endpoint_in_bounds(
    width: i32,
    height: i32,
    unit_x: i32,
    unit_y: i32,
    target_col: i32,
    target_row: i32,
    target_x: i32,
    range: i32,
    avoidance_rule_flag: bool,
    flying_no_water: bool,
    ground_avoid_buildings: bool,
    target_distance_squared: &impl TargetDistanceSquared,
    water_bit: &impl CellPredicate,
    overlay_blocked: &impl CellPredicate,
) -> i32 {
    let extent = range / CELL_UNITS + 1;
    let low_col = (target_col - extent).max(0);
    let high_col = (target_col + extent).min(width - 1);
    let low_row = (target_row - extent).max(0);
    let high_row = (target_row + extent).min(height - 1);
    let use_water_rank = !avoidance_rule_flag || !flying_no_water;
    let use_overlay_rank = !avoidance_rule_flag && ground_avoid_buildings;
    if low_col > high_col {
        return -1;
    }
    let left_to_right = unit_x < width * (CELL_UNITS / 2);
    let range_squared = range * range;
    let centre = |cell: i32| cell * CELL_UNITS + CELL_UNITS / 2;
    let in_range =
        |col: i32, row: i32| target_distance_squared.distance_squared(centre(col), centre(row)) <= range_squared;
    let rank = |col: i32, row: i32| {
        if (use_water_rank && water_bit.test(col, row) != 0)
            || (use_overlay_rank && overlay_blocked.test(col, row) != 0)
        {
            RANK_AVOIDED
        } else {
            RANK_PLAIN
        }
    };
    let nearest_to_target = target_x.div_euclid(CELL_UNITS).clamp(low_col, high_col);
    let unit_col = unit_x.div_euclid(CELL_UNITS);

    let mut best = -1;
    let mut best_rank = 0;
    let mut best_distance = i32::MAX;
    for row in low_row..=high_row {
        let row_dy = (centre(row) - unit_y) * (centre(row) - unit_y);
        if best_rank == RANK_PLAIN && row_dy >= best_distance {
            continue;
        }
        if !in_range(nearest_to_target, row) {
            continue;
        }
        let first = bisect(low_col, nearest_to_target, |col| in_range(col, row));
        let last = -bisect(-high_col, -nearest_to_target, |col| in_range(-col, row));
        let start = unit_col.clamp(first, last);
        let distance_at = |col: i32| (centre(col) - unit_x) * (centre(col) - unit_x) + row_dy;
        // Two runs of strictly growing distance; equal heads go in scan order.
        let mut left = start - 1;
        let mut right = start;
        let mut row_best = None;
        while left >= first || right <= last {
            let take_left = if left < first {
                false
            } else if right > last {
                true
            } else {
                let (l, r) = (distance_at(left), distance_at(right));
                l < r || (l == r && left_to_right)
            };
            let col = if take_left { left } else { right };
            if take_left {
                left -= 1;
            } else {
                right += 1;
            }
            let distance = distance_at(col);
            if best_rank == RANK_PLAIN && distance >= best_distance {
                break;
            }
            let cell_rank = rank(col, row);
            if row_best.is_none() {
                row_best = Some((col, cell_rank, distance));
            }
            if cell_rank == RANK_PLAIN {
                row_best = Some((col, cell_rank, distance));
                break;
            }
        }
        if let Some((col, cell_rank, distance)) = row_best
            && (cell_rank > best_rank || (cell_rank == best_rank && distance < best_distance))
        {
            best = (col << 16) | row;
            best_rank = cell_rank;
            best_distance = distance;
        }
    }
    if best_distance == i32::MAX {
        return -1;
    }
    best
}

/// The lowest column in `low..=high` from which `ok` holds through `high`; `ok(high)` holds and `ok` is
/// monotone (false then true).
fn bisect(mut low: i32, mut high: i32, ok: impl Fn(i32) -> bool) -> i32 {
    while low < high {
        let mid = low + (high - low) / 2;
        if ok(mid) {
            high = mid;
        } else {
            low = mid + 1;
        }
    }
    high
}
