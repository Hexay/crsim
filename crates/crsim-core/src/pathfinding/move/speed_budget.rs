//! How many game units an entity may move during one visit: the speed column through the percent
//! modifiers and the charge multiplier, or a state's own column, or zero.

use super::movement_state::MovementState;
use super::speed_config::SpeedConfig;
use super::speed_globals::SpeedGlobals;
use super::speed_inputs::SpeedInputs;
use crate::pathfinding::grid_entity_state as states;
use crate::pathfinding::math::fixed_math;

const PERCENT: i32 = 100;
const CLONE_STEP_NUMERATOR: i32 = 250;
const CLONE_STEP_DENOMINATOR: i32 = 500;

pub fn speed_budget(entity: &SpeedInputs, config: &SpeedConfig, globals: &SpeedGlobals) -> i32 {
    if (entity.flags & (entity.flag_bits.no_move() | entity.flag_bits.no_move_allow_attract())) != 0
    {
        return 0;
    }
    if entity.has_targeting_component {
        if targeting_active(entity) {
            return 0;
        }
        // A unit waiting for its pingpong projectile to come back stands, whatever its state.
        if entity.resume_delay_ms > 0 {
            return 0;
        }
    }
    if entity.block_countdown_ms > 0 {
        return 0;
    }
    let state = entity.state;
    if states::in_mask(state, states::SPEED_ZERO_STATES) {
        return 0;
    }
    if state == states::DASHING || state == states::JUMPING {
        return config.jump_speed;
    }
    if state == states::SPAWN_PATHFIND {
        return config.spawn_pathfind_speed;
    }
    if state == states::INGAME_PATHFIND {
        return config.ingame_pathfind_speed;
    }
    if state == states::CLONE_SETUP {
        let x = fixed_math::div_or_zero(
            globals.clone_distance_x * CLONE_STEP_NUMERATOR,
            CLONE_STEP_DENOMINATOR,
        );
        let y = fixed_math::div_or_zero(
            globals.clone_distance_y * CLONE_STEP_NUMERATOR,
            CLONE_STEP_DENOMINATOR,
        );
        return x.max(y);
    }
    if entity.has_targeting_component && entity.special_load_pending != 0 {
        return 0;
    }
    let speed = speed_modifier(&entity.modifier_percents, config.speed);
    if !entity.has_movement_component || entity.charge_progress < MovementState::CHARGE_COMPLETE {
        return speed;
    }
    fixed_math::div_or_zero(config.charge_speed_multiplier * speed, PERCENT)
}

/// Each division truncates, so applying the boost before the slow is observable.
pub fn speed_modifier(percents: &[i32], base: i32) -> i32 {
    let mut boost = PERCENT;
    let mut slow = 0;
    for &percent in percents {
        if percent >= 1 {
            boost = percent.max(boost);
        } else if percent < 0 {
            slow = slow.max(-percent);
        }
    }
    let remaining = (PERCENT - slow).clamp(0, PERCENT);
    fixed_math::div_or_zero(
        fixed_math::div_or_zero(boost * base, PERCENT) * remaining,
        PERCENT,
    )
}

pub(crate) fn targeting_active(entity: &SpeedInputs) -> bool {
    entity.has_targeting_component && entity.dash_windup > 0
}
