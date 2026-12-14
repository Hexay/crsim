//! Pathfinding/move: the dash start (where a dash is aimed, the facing, the state).

#[path = "pathfinding_move_stub/mod.rs"]
mod stub;
#[path = "pathfinding_move_support/mod.rs"]
mod support;

use crsim_core::pathfinding::grid::route::Route;
use crsim_core::pathfinding::grid_entities::{EntityRef, GridArena};
use crsim_core::pathfinding::grid_entity::GridEntity;
use crsim_core::pathfinding::grid_entity_state as states;
use crsim_core::pathfinding::r#move::dash_start;
use crsim_core::pathfinding::r#move::movement_config::MovementConfig;
use crsim_core::pathfinding::r#move::movement_state::MovementState;
use support::{bits, no_tables};

const WIDTH: i32 = 36;
const HEIGHT: i32 = 64;

/// A Bandit-sized dasher, radius 600, facing up the arena.
fn dasher_at(x: i32, y: i32) -> (GridArena, EntityRef) {
    let mut arena = GridArena::default();
    let owner = arena.push(GridEntity {
        flag_bits: bits(),
        x,
        y,
        collision_radius: 600,
        dir_x: 0,
        dir_y: 256,
        state: states::MOVING,
        ..GridEntity::default()
    });
    (arena, owner)
}

/// Runs the start with a setter that records the states asked for, in order.
fn start(
    arena: &mut GridArena,
    owner: EntityRef,
    movement: &mut MovementState,
    config: &MovementConfig,
    x: i32,
    y: i32,
) -> Vec<i32> {
    let mut asked = Vec::new();
    let mut setter = |w: &mut GridArena, entity: EntityRef, state: i32| {
        asked.push(state);
        w.entities[entity.index()].state = state;
    };
    dash_start::start(
        arena,
        owner,
        Some(movement),
        config,
        x,
        y,
        500,
        1,
        WIDTH,
        HEIGHT,
        &mut setter,
    );
    asked
}

#[test]
fn the_bandit_stops_short_of_the_knight() {
    if no_tables() {
        return;
    }
    // A Knight at (3687, 16486), radius 500: the point pulled back 1100 toward the Bandit is
    // (3683, 15386), in node 1087.
    let (mut arena, owner) = dasher_at(3665, 10965);
    let mut movement = MovementState::for_side(0, 3665, 10965);
    let asked = start(
        &mut arena,
        owner,
        &mut movement,
        &MovementConfig::for_ground_unit(),
        3687,
        16486,
    );
    let o = &arena.entities[owner.index()];
    assert_eq!(movement.route, Route::of(&[1087]));
    assert_eq!(movement.dash_stops_in_range, 1);
    assert_eq!((o.dir_x, o.dir_y), (1, 256));
    assert_eq!(asked, vec![states::DASHING]);
    assert_ne!(o.pending_flags & bits().dashing(), 0);
    assert_eq!(o.x, 3665, "the start moves nothing");
}

#[test]
fn a_close_dasher_dashes_where_it_stands() {
    if no_tables() {
        return;
    }
    let (mut arena, owner) = dasher_at(3750, 15250);
    let mut movement = MovementState::for_side(0, 3750, 15250);
    start(
        &mut arena,
        owner,
        &mut movement,
        &MovementConfig::for_ground_unit(),
        3900,
        15700,
    );
    assert_eq!(movement.route, Route::of(&[30 * WIDTH + 7]));
}

#[test]
fn a_dasher_on_the_column_keeps_its_facing() {
    if no_tables() {
        return;
    }
    let (mut arena, owner) = dasher_at(3500, 10000);
    arena.entities[owner.index()].dir_x = 181;
    arena.entities[owner.index()].dir_y = 181;
    let mut movement = MovementState::for_side(0, 3500, 10000);
    start(
        &mut arena,
        owner,
        &mut movement,
        &MovementConfig::for_ground_unit().with_jump(false, 3000),
        3500,
        14000,
    );
    let o = &arena.entities[owner.index()];
    assert_eq!((o.dir_x, o.dir_y), (181, 181));
    assert_eq!(movement.dash_stops_in_range, 0);
}

#[test]
fn no_dash_stops_everything() {
    if no_tables() {
        return;
    }
    let (mut arena, owner) = dasher_at(3665, 10965);
    arena.entities[owner.index()].flags = bits().no_dash();
    let mut movement = MovementState::for_side(0, 3665, 10965);
    movement.route = Route::of(&[1159, 1123]);
    let asked = start(
        &mut arena,
        owner,
        &mut movement,
        &MovementConfig::for_ground_unit(),
        3687,
        16486,
    );
    assert_eq!(movement.route, Route::of(&[1159, 1123]));
    assert!(asked.is_empty());
    assert_eq!(arena.entities[owner.index()].state, states::MOVING);
}
