//! The pull of an attracting buff (Tornado), added to the push accumulators as one more push that
//! lifts the push cap and, on the ground, keeps the grid move off the water.

use super::movement_state::MovementState;
use crate::pathfinding::grid_entity_state;
use crate::pathfinding::math::fixed_math;

const PERCENT: i32 = 100;

const MASS_SCALE: i32 = 1000;

/// Every product wraps in i32 on purpose.
#[allow(clippy::too_many_arguments)]
pub fn push(
    component: &mut MovementState,
    dx: i32,
    mut dy: i32,
    attract_percentage: i32,
    lateral_percentage: i32,
    mass_factor: i32,
    speed_factor: i32,
    state: i32,
    speed: i32,
    jump_height: i32,
    side: i32,
    mass: i32,
    air: bool,
    hovering: bool,
) {
    let mut length_squared = dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy));
    if length_squared == 0 {
        dy = if (side & 1) == 0 { -1 } else { 1 };
        length_squared = 1;
    }
    let length = fixed_math::isqrt(length_squared).max(1);
    if state == grid_entity_state::JUMPING {
        return;
    }
    if state == grid_entity_state::DASHING && jump_height > 0 {
        return;
    }
    let mut attract = attract_percentage;
    let mut lateral = lateral_percentage;
    if speed_factor >= 1 {
        attract = speed_factor
            .wrapping_mul(attract_percentage)
            .wrapping_mul(speed)
            / PERCENT;
        lateral = speed_factor
            .wrapping_mul(lateral_percentage)
            .wrapping_mul(speed)
            / PERCENT;
    }
    if mass_factor >= 1 {
        let weight = mass.wrapping_mul(mass_factor).min(MASS_SCALE);
        attract = attract.wrapping_add(weight.wrapping_mul(attract) / -MASS_SCALE);
        lateral = lateral.wrapping_add(weight.wrapping_mul(lateral) / -MASS_SCALE);
    }
    let radial = attract / PERCENT;
    let sideways = lateral / PERCENT;
    let push_x = radial
        .wrapping_mul(dx)
        .wrapping_sub(sideways.wrapping_mul(dy));
    let push_y = radial
        .wrapping_mul(dy)
        .wrapping_add(sideways.wrapping_mul(dx));
    component.push_x += push_x / length;
    component.push_y += push_y / length;
    component.push_stuck = if air || hovering { 0 } else { 1 };
    component.push_unclamped = 1;
    component.push_count += 1;
}
