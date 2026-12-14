//! Pathfinding/move: the speed budget (the budget and the three gates).

use crsim_core::pathfinding::entity_flags::EntityFlags;
use crsim_core::pathfinding::grid_entity_state as states;
use crsim_core::pathfinding::r#move::movement_gates::{avoidance_gate, facing_gate, push_gate};
use crsim_core::pathfinding::r#move::movement_state::MovementState;
use crsim_core::pathfinding::r#move::speed_budget::{speed_budget, speed_modifier};
use crsim_core::pathfinding::r#move::speed_config::SpeedConfig;
use crsim_core::pathfinding::r#move::speed_globals::SpeedGlobals;
use crsim_core::pathfinding::r#move::speed_inputs::SpeedInputs;

const KNIGHT_SPEED: i32 = 60;

fn config() -> SpeedConfig {
    SpeedConfig::for_ground_unit(KNIGHT_SPEED)
}

fn inputs(state: i32) -> SpeedInputs {
    SpeedInputs {
        flags: 0,
        flag_bits: EntityFlags::NONE,
        state,
        has_targeting_component: false,
        dash_windup: 0,
        resume_delay_ms: 0,
        special_load_pending: 0,
        block_countdown_ms: 0,
        modifier_percents: Vec::new(),
        has_movement_component: true,
        charge_progress: -1,
    }
}

fn budget(entity: &SpeedInputs, config: &SpeedConfig) -> i32 {
    speed_budget(entity, config, &SpeedGlobals::standard())
}

#[test]
fn moving_ground_unit_spends_its_whole_speed() {
    assert_eq!(budget(&inputs(states::MOVING), &config()), 60);
}

#[test]
fn states_that_hold_still_spend_nothing() {
    assert_eq!(budget(&inputs(states::ATTACKING), &config()), 0);
    assert_eq!(budget(&inputs(states::DEPLOYING), &config()), 0);
}

#[test]
fn pathfind_states_use_their_own_speed_columns() {
    assert_eq!(budget(&inputs(states::SPAWN_PATHFIND), &config()), 0);
    assert_eq!(budget(&inputs(states::INGAME_PATHFIND), &config()), 0);
}

#[test]
fn a_dash_wind_up_stops_the_unit_even_while_moving() {
    let winding_up = SpeedInputs {
        has_targeting_component: true,
        dash_windup: 1,
        ..inputs(states::MOVING)
    };
    assert_eq!(budget(&winding_up, &config()), 0);
    assert_eq!(facing_gate(&winding_up), 0);
    assert_eq!(avoidance_gate(&winding_up), 0);
    assert_eq!(push_gate(&winding_up, &config()), 0);
}

#[test]
fn a_slow_modifier_scales_the_budget_down() {
    let slowed = SpeedInputs {
        modifier_percents: vec![-35],
        ..inputs(states::MOVING)
    };
    assert_eq!(budget(&slowed, &config()), 39);
}

#[test]
fn the_largest_boost_and_the_largest_slow_both_apply() {
    assert_eq!(speed_modifier(&[130, -35], 60), 50);
}

#[test]
fn a_complete_charge_scales_the_budget_by_its_multiplier() {
    let doubled = SpeedConfig {
        speed: KNIGHT_SPEED,
        jump_speed: 0,
        spawn_pathfind_speed: 0,
        ingame_pathfind_speed: 0,
        charge_speed_multiplier: 200,
        ingame_pathfind_visible: false,
    };
    let charged = SpeedInputs {
        charge_progress: MovementState::CHARGE_COMPLETE,
        ..inputs(states::MOVING)
    };
    assert_eq!(budget(&charged, &doubled), 120);
}

#[test]
fn the_budget_gives_one_displacement_per_tick_for_a_ground_unit() {
    assert_eq!(budget(&inputs(states::MOVING), &config()) / 250, 0);
}

#[test]
fn the_facing_gate_is_shut_in_the_states_that_may_not_turn() {
    assert_eq!(facing_gate(&inputs(states::STANDING)), 0);
    assert_eq!(facing_gate(&inputs(states::ATTACKING)), 0);
    assert_eq!(facing_gate(&inputs(states::CLONE_SETUP)), 0);
    assert_eq!(facing_gate(&inputs(states::MOVING)), 1);
}

#[test]
fn the_push_gate_is_shut_while_spawn_pathfinding() {
    assert_eq!(push_gate(&inputs(states::SPAWN_PATHFIND), &config()), 0);
    assert_eq!(push_gate(&inputs(states::MOVING), &config()), 1);
    assert_eq!(push_gate(&inputs(states::ATTACKING), &config()), 1);
}

#[test]
fn the_avoidance_gate_is_shut_while_dashing_or_jumping() {
    assert_eq!(avoidance_gate(&inputs(states::DASHING)), 0);
    assert_eq!(avoidance_gate(&inputs(states::JUMPING)), 0);
    assert_eq!(avoidance_gate(&inputs(states::MOVING)), 1);
}
