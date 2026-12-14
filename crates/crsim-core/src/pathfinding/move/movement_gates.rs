//! The facing, avoidance and push gates the follower asks before it turns, steers or pushes an
//! entity; 1 for yes, 0 for no.

use super::speed_budget::targeting_active;
use super::speed_config::SpeedConfig;
use super::speed_inputs::SpeedInputs;
use crate::pathfinding::grid_entity_state as states;

pub fn facing_gate(entity: &SpeedInputs) -> i32 {
    if states::in_mask(entity.state, states::FACING_GATE_MASK) {
        return 0;
    }
    if targeting_active(entity) {
        return 0;
    }
    if entity.block_countdown_ms < 1 {
        1
    } else {
        0
    }
}

pub fn avoidance_gate(entity: &SpeedInputs) -> i32 {
    if (entity.flags & entity.flag_bits.no_check_avoidance()) != 0 {
        return 0;
    }
    if states::in_mask(entity.state, states::AVOIDANCE_GATE_MASK) {
        return 0;
    }
    if entity.has_targeting_component {
        if entity.special_load_pending != 0 {
            return 0;
        }
        if targeting_active(entity) {
            return 0;
        }
    }
    if entity.block_countdown_ms < 1 {
        1
    } else {
        0
    }
}

pub fn push_gate(entity: &SpeedInputs, config: &SpeedConfig) -> i32 {
    if targeting_active(entity) {
        return 0;
    }
    if (entity.flags & entity.flag_bits.no_check_collisions()) != 0 {
        return 0;
    }
    if entity.block_countdown_ms > 0 {
        return 0;
    }
    let state = entity.state;
    // Unsigned comparison: a negative state falls straight through to 1.
    if (state as u32) <= (states::FOLLOWING_REMOVED_BUILDING as u32) {
        if states::in_mask(state, states::PUSH_GATE_MASK) {
            return 0;
        }
        if state == states::INGAME_PATHFIND {
            return if config.ingame_pathfind_visible { 1 } else { 0 };
        }
    }
    1
}
