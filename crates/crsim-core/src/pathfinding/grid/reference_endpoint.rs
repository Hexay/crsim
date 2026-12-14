//! The cell a unit is routed to in order to reach its target: a square scan around the target's
//! cell, ranking cells within range (2 plain, 1 avoided) and then by distance to the unit.
//! split: reference_endpoint/nearest.rs holds routing's faster scan with the same answer.

mod nearest;

pub use nearest::select_endpoint_in_bounds;

use super::cell_predicate::CellPredicate;
use super::cell_visitor::CellVisitor;
use super::target_distance_squared::TargetDistanceSquared;
use super::tile_map::CELL_UNITS;

const RANK_PLAIN: i32 = 2;
const RANK_AVOIDED: i32 = 1;

/// Cell coordinates on the ordinary branch, but raw world coordinates when `fallback` is set.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Destination {
    pub x: i32,
    pub y: i32,
    pub fallback: bool,
}

/// The acceptance routing actually supplies: every cell inside the map.
pub fn every_cell_in_bounds(width: i32, height: i32) -> impl Fn(i32, i32) -> i32 {
    move |col, row| {
        if col >= 0 && row >= 0 && col < width && row < height {
            1
        } else {
            0
        }
    }
}

/// The chosen cell packed as `(col << 16) | row`, or -1 when no cell qualified. Columns run left
/// to right only while the unit is strictly left of the centre line.
#[allow(clippy::too_many_arguments, clippy::if_same_then_else)]
pub fn select_endpoint(
    width: i32,
    height: i32,
    unit_x: i32,
    unit_y: i32,
    target_col: i32,
    target_row: i32,
    range: i32,
    avoidance_rule_flag: bool,
    flying_no_water: bool,
    ground_avoid_buildings: bool,
    accepted: &impl CellPredicate,
    target_distance_squared: &impl TargetDistanceSquared,
    water_bit: &impl CellPredicate,
    overlay_blocked: &impl CellPredicate,
    mut visitor: Option<&mut dyn CellVisitor>,
) -> i32 {
    let extent = range / CELL_UNITS + 1;
    let low_col = (target_col - extent).max(0);
    let high_col = (target_col + extent).min(width - 1);
    let low_row = (target_row - extent).max(0);
    let high_row = (target_row + extent).min(height - 1);
    let use_water_rank = !avoidance_rule_flag || !flying_no_water;
    let use_overlay_rank = !avoidance_rule_flag && ground_avoid_buildings;
    let left_to_right = unit_x < width * (CELL_UNITS / 2);

    let mut best = -1;
    let mut best_rank = 0;
    let mut best_distance = i32::MAX;
    for row in low_row..=high_row {
        let columns = high_col - low_col + 1;
        for step in 0..columns {
            let col = if left_to_right {
                low_col + step
            } else {
                high_col - step
            };
            if let Some(visitor) = visitor.as_deref_mut() {
                visitor.visit(col, row);
            }
            if accepted.test(col, row) == 0 {
                continue;
            }
            let centre_x = col * CELL_UNITS + CELL_UNITS / 2;
            let centre_y = row * CELL_UNITS + CELL_UNITS / 2;
            let distance = (centre_x - unit_x) * (centre_x - unit_x)
                + (centre_y - unit_y) * (centre_y - unit_y);
            // Speed skip only: such a cell cannot win; acceptance above is still asked (stateful).
            if best_rank == RANK_PLAIN && distance >= best_distance {
                continue;
            }
            if target_distance_squared.distance_squared(centre_x, centre_y) > range * range {
                continue;
            }
            let rank = if use_water_rank {
                if water_bit.test(col, row) != 0 {
                    RANK_AVOIDED
                } else if use_overlay_rank && overlay_blocked.test(col, row) != 0 {
                    RANK_AVOIDED
                } else {
                    RANK_PLAIN
                }
            } else if use_overlay_rank && overlay_blocked.test(col, row) != 0 {
                RANK_AVOIDED
            } else {
                RANK_PLAIN
            };
            if rank > best_rank || (rank == best_rank && distance < best_distance) {
                best = (col << 16) | row;
                best_rank = rank;
                best_distance = distance;
            }
        }
    }
    if best_distance == i32::MAX {
        return -1;
    }
    // The winner is offered to the acceptance test once more and the answer discarded.
    accepted.test(best >> 16, best & 0xffff);
    best
}

/// A negative `packed` hands back the target's world position unconverted, as the game does.
pub fn reference_endpoint_and_fallback(
    packed: i32,
    target_world_x: i32,
    target_world_y: i32,
) -> Destination {
    if packed < 0 {
        return Destination {
            x: target_world_x,
            y: target_world_y,
            fallback: true,
        };
    }
    Destination {
        x: unpack_col(packed),
        y: unpack_row(packed),
        fallback: false,
    }
}

pub fn unpack_col(packed: i32) -> i32 {
    packed >> 16
}

pub fn unpack_row(packed: i32) -> i32 {
    packed & 0xffff
}
