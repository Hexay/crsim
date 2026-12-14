//! The geometric test that decides whether an attacker may hit a target: squared, 32-bit, the
//! squared distance saturating and the thresholds wrapping products in i32 on purpose.

use super::attack_range;
use super::sight_range;
use super::targeting_state::TargetingState;
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::math::fixed_math;

pub fn squared_distance(px: i32, py: i32, x: i32, y: i32) -> i32 {
    fixed_math::squared_distance(px, py, x, y)
}

pub fn range_test(
    target: EntityRef,
    x: i32,
    y: i32,
    range: i32,
    minimum_range: i32,
    inner_only: bool,
    w: &impl GridEntities,
) -> bool {
    let entity = w.grid(target);
    let radius = entity.collision_radius;
    let outer = (radius + range).wrapping_mul(radius + range);
    let squared = squared_distance(entity.x, entity.y, x, y);
    if minimum_range >= 1 {
        let inner = (radius + minimum_range).wrapping_mul(radius + minimum_range);
        let beyond_inner = squared >= inner;
        return if inner_only {
            beyond_inner
        } else {
            squared <= outer && beyond_inner
        };
    }
    squared <= outer || inner_only
}

pub fn reference_in_range(
    t: &TargetingState,
    target: EntityRef,
    extension: i32,
    w: &impl GridEntities,
) -> bool {
    let range = attack_range::attack_range(t, w);
    let minimum = attack_range::min_range(t);
    let owner = w.grid(t.owner);
    range_test(
        target,
        owner.x,
        owner.y,
        range + extension,
        minimum,
        false,
        w,
    )
}

/// The bound is squared in 32 bits and compared signed, so a bound of 46,341 or more wraps.
pub fn touch(t: &TargetingState, target: EntityRef, w: &impl GridEntities) -> bool {
    let bound = w.grid(target).collision_radius + sight_range::sight_range(t) / 2;
    let owner = w.grid(t.owner);
    let squared = squared_distance(owner.x, owner.y, w.grid(target).x, w.grid(target).y);
    squared <= bound.wrapping_mul(bound)
}
