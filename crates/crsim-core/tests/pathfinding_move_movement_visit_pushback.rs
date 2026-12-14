//! Pathfinding/move: the movement visit, the block countdown, pushback and charge tests.

#[path = "pathfinding_move_stub/mod.rs"]
mod stub;
#[path = "pathfinding_move_support/mod.rs"]
mod support;
#[path = "pathfinding_move_visit_fixture/mod.rs"]
mod fixture;

use crsim_core::pathfinding::r#move::movement_config::MovementConfig;
use crsim_core::pathfinding::r#move::movement_globals::MovementGlobals;
use crsim_core::pathfinding::r#move::movement_state::MovementState;
use fixture::{F, setup};
use support::{WIDTH, bits, no_tables};

impl F {
    /// An attack's own pushback in flight, with a complete charge on a row with a charge range.
    fn visit_charged_recoil(&mut self, reset: bool) -> i32 {
        let m = &mut self.component;
        m.pushback_in_flight = 1;
        m.attack_pushback = 1;
        m.pushback_budget = 60;
        m.target_x = 3250;
        m.target_y = 10250;
        m.charge_progress = MovementState::CHARGE_COMPLETE;
        let config = MovementConfig::for_ground_unit().with_charge(300);
        let globals = MovementGlobals::for_standard_arena(WIDTH)
            .with_reset_charge_during_pushback_when_movement_disabled(reset);
        self.visit_with(&config, &globals);
        self.component.charge_progress
    }
}

#[test]
fn a_block_countdown_that_runs_out_clears_the_pushback_budget() {
    let mut f = setup();
    f.component.block_countdown = 1;
    f.component.pushback_budget = 60;
    f.component.target_x = 3500;
    f.component.target_y = 10000;
    f.visit();
    assert_eq!(f.component.block_countdown, 0);
    assert_eq!(f.component.pushback_budget, 0);
}

fn in_flight(budget: i32) -> F {
    let mut f = setup();
    f.component.pushback_in_flight = 1;
    f.component.pushback_budget = budget;
    f.component.target_x = 3250;
    f.component.target_y = 10250;
    f.visit();
    f
}

#[test]
fn an_in_flight_pushback_loses_twenty_five_of_its_budget_per_visit() {
    let f = in_flight(60);
    assert_eq!(f.component.pushback_budget, 35);
    assert_eq!(f.component.pushback_in_flight, 1);
}

#[test]
fn a_pushback_ends_once_its_budget_goes_negative() {
    let f = in_flight(10);
    assert_eq!(f.component.pushback_budget, -15);
    assert_eq!(f.component.pushback_in_flight, 0);
}

#[test]
fn under_the_charge_reset_a_no_move_tag_takes_the_charge_of_a_unit_pushed_back() {
    if no_tables() {
        return;
    }
    let mut f = setup();
    f.o().flag_bits = bits();
    for tag in [bits().no_move(), bits().no_move_allow_attract()] {
        f.o().flags = tag;
        assert_eq!(f.visit_charged_recoil(true), 0);
        assert_eq!(f.visit_charged_recoil(false), MovementState::CHARGE_COMPLETE);
    }
}

#[test]
fn under_the_charge_reset_buffs_that_stop_the_unit_take_the_charge_of_a_unit_pushed_back() {
    let mut f = setup();
    f.queries.has_modifier_component = true;
    f.queries.row_speed = 60;
    // A slow that leaves something of the speed keeps the charge.
    f.queries.speed_percents = vec![-50];
    assert_eq!(f.visit_charged_recoil(true), MovementState::CHARGE_COMPLETE);
    // A stun scales the speed to 0.
    f.queries.speed_percents = vec![-100];
    assert_eq!(f.visit_charged_recoil(true), 0);
    assert_eq!(f.visit_charged_recoil(false), MovementState::CHARGE_COMPLETE);
    // A row without speed, or a unit without the modifier component, is not stopped by buffs.
    f.queries.row_speed = 0;
    assert_eq!(f.visit_charged_recoil(true), MovementState::CHARGE_COMPLETE);
    f.queries.row_speed = 60;
    f.queries.has_modifier_component = false;
    assert_eq!(f.visit_charged_recoil(true), MovementState::CHARGE_COMPLETE);
}
