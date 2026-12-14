//! Pathfinding/move: the buff push (an attracting buff's pull on the accumulators).

use crsim_core::pathfinding::grid_entity_state as states;
use crsim_core::pathfinding::r#move::buff_push;
use crsim_core::pathfinding::r#move::movement_state::MovementState;

const TORNADO: i32 = 360;

fn fresh() -> MovementState {
    MovementState::for_side(0, 3500, 10000)
}

fn accumulators(c: &MovementState) -> [i32; 5] {
    [
        c.push_x,
        c.push_y,
        c.push_count,
        c.push_stuck,
        c.push_unclamped,
    ]
}

/// A pull with no lateral share and no mass factor, at a speed factor of 100.
#[allow(clippy::too_many_arguments)]
fn pull(
    mut component: MovementState,
    dx: i32,
    dy: i32,
    state: i32,
    speed: i32,
    jump_height: i32,
    side: i32,
    air: bool,
    hovering: bool,
) -> [i32; 5] {
    buff_push::push(
        &mut component,
        dx,
        dy,
        TORNADO,
        0,
        0,
        100,
        state,
        speed,
        jump_height,
        side,
        6,
        air,
        hovering,
    );
    accumulators(&component)
}

/// `BuffPush.push` on a fresh component at state MOVING, speed 60, side 1, mass 6, on the ground.
fn push(dx: i32, dy: i32, attract: i32, lateral: i32, mass_factor: i32, speed_factor: i32) -> [i32; 5] {
    let mut c = fresh();
    buff_push::push(
        &mut c,
        dx,
        dy,
        attract,
        lateral,
        mass_factor,
        speed_factor,
        states::MOVING,
        60,
        0,
        1,
        6,
        false,
        false,
    );
    accumulators(&c)
}

#[test]
fn the_share_of_the_configured_speed() {
    assert_eq!(
        pull(fresh(), 4083, -517, states::MOVING, 45, 0, 1, false, false),
        [160, -20, 1, 1, 1]
    );
    assert_eq!(
        pull(fresh(), 2463, -1537, states::MOVING, 60, 0, 1, false, false),
        [183, -114, 1, 1, 1]
    );
    assert_eq!(
        pull(fresh(), -7, -3, states::MOVING, 60, 0, 1, false, false),
        [-216, -92, 1, 1, 1],
        "past the centre, truncating toward zero"
    );
}

#[test]
fn flying_and_hovering_units_are_not_clamped() {
    assert_eq!(
        pull(fresh(), -3000, 4000, states::MOVING, 90, 0, 0, true, false),
        [-194, 259, 1, 0, 1]
    );
    assert_eq!(
        pull(fresh(), -3000, 4000, states::MOVING, 60, 0, 0, false, true),
        [-129, 172, 1, 0, 1]
    );
}

#[test]
fn on_the_centre_it_is_pulled_toward_its_back_line() {
    assert_eq!(
        pull(fresh(), 0, 0, states::MOVING, 60, 0, 0, false, false),
        [0, -216, 1, 1, 1]
    );
    assert_eq!(
        pull(fresh(), 0, 0, states::MOVING, 60, 0, 1, false, false),
        [0, 216, 1, 1, 1]
    );
    assert_eq!(
        pull(fresh(), 0, 0, states::MOVING, 60, 0, 2, false, false),
        [0, -216, 1, 1, 1],
        "by the side's low bit"
    );
}

#[test]
fn jumping_and_jumping_dashes_are_skipped() {
    assert_eq!(
        pull(fresh(), 100, 0, states::JUMPING, 60, 0, 1, false, false),
        [0, 0, 0, 0, 0]
    );
    assert_eq!(
        pull(fresh(), 100, 0, states::DASHING, 60, 500, 1, false, false),
        [0, 0, 0, 0, 0]
    );
    assert_eq!(
        pull(fresh(), 100, 0, states::DASHING, 60, 0, 1, false, false),
        [216, 0, 1, 1, 1]
    );
}

#[test]
fn it_adds_to_the_accumulators() {
    let mut component = fresh();
    component.push_x = 10;
    component.push_y = -20;
    component.push_count = 2;
    assert_eq!(
        pull(component, 3000, 4000, states::MOVING, 60, 0, 1, false, false),
        [139, 152, 3, 1, 1]
    );
}

#[test]
fn lateral_mass_and_no_speed_factor() {
    assert_eq!(push(3000, 4000, 0, 200, 0, 100), [-96, 72, 1, 1, 1]);
    assert_eq!(push(3000, 4000, TORNADO, 0, 50, 100), [90, 120, 1, 1, 1]);
    assert_eq!(
        push(3000, 4000, TORNADO, 0, 500, 100),
        [0, 0, 1, 1, 1],
        "at most to nothing"
    );
    assert_eq!(push(3000, 4000, TORNADO, 0, 0, 0), [1, 2, 1, 1, 1]);
}
