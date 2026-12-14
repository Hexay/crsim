//! Pathfinding/move: the avoidance handler, obstacles and who is skipped (blockers and
//! several neighbours are in pathfinding_move_avoidance_blockers.rs).

#[path = "pathfinding_move_stub/mod.rs"]
mod stub;
#[path = "pathfinding_move_support/mod.rs"]
mod support;

use crsim_core::pathfinding::grid::route::Route;
use crsim_core::pathfinding::grid_entity_state as states;
use support::{Avoid, GOAL_NODE, NEXT_NODE, bits, no_tables};

#[test]
fn an_obstacle_on_the_next_waypoint_drops_it() {
    if no_tables() {
        return;
    }
    let mut f = Avoid::new();
    f.component.route = Route::of(&[GOAL_NODE, NEXT_NODE]);
    let o = f.obstacle(2, 3750, 10750);
    f.run(&[o]);
    assert_eq!(f.route(), vec![GOAL_NODE]);
    assert_eq!(f.blend(), -200);
}

#[test]
fn an_obstacle_away_from_the_waypoint_keeps_the_route() {
    if no_tables() {
        return;
    }
    let mut f = Avoid::new();
    f.component.route = Route::of(&[GOAL_NODE, NEXT_NODE]);
    let o = f.obstacle(2, 4350, 10750);
    f.run(&[o]);
    assert_eq!(f.route(), vec![GOAL_NODE, NEXT_NODE]);
    assert_eq!(f.blend(), -200);
}

#[test]
fn an_obstacle_on_the_only_waypoint_keeps_it() {
    if no_tables() {
        return;
    }
    let mut f = Avoid::new();
    f.component.route = Route::of(&[NEXT_NODE]);
    let o = f.obstacle(2, 3750, 10750);
    f.run(&[o]);
    assert_eq!(f.route(), vec![NEXT_NODE]);
    assert_eq!(f.blend(), -200);
}

fn blend_after_obstacle(start: i32, x: i32) -> i32 {
    let mut f = Avoid::new();
    f.component.route = Route::of(&[NEXT_NODE]);
    f.component.avoidance_blend = start;
    let o = f.obstacle(2, x, 10200);
    f.run(&[o]);
    f.blend()
}

#[test]
fn an_obstacle_sets_the_blend_by_side() {
    if no_tables() {
        return;
    }
    assert_eq!(blend_after_obstacle(0, 3000), 200);
    assert_eq!(blend_after_obstacle(0, 4000), -200);
}

#[test]
fn an_obstacle_nudges_an_existing_blend() {
    if no_tables() {
        return;
    }
    assert_eq!(blend_after_obstacle(100, 3000), 120);
    assert_eq!(blend_after_obstacle(100, 4000), 80);
    assert_eq!(blend_after_obstacle(195, 3000), 200);
    assert_eq!(blend_after_obstacle(-195, 4000), -200);
}

#[test]
fn a_mover_flagged_as_an_obstacle_drops_the_waypoint() {
    if no_tables() {
        return;
    }
    let mut f = Avoid::new();
    f.component.route = Route::of(&[GOAL_NODE, NEXT_NODE]);
    let other = f.mover(2, 3750, 10750, (0, 256), states::MOVING);
    f.entity(other).flags = bits().avoidance_as_obstacle();
    f.run(&[other]);
    assert_eq!(f.route(), vec![GOAL_NODE]);
    assert_eq!(f.blend(), -200);
}

fn owner_flagged(flag: i64) {
    let mut f = Avoid::new();
    f.component.route = Route::of(&[GOAL_NODE, NEXT_NODE]);
    let owner = f.owner;
    f.entity(owner).flags = flag;
    let o = f.obstacle(2, 3750, 10750);
    f.run(&[o]);
    assert_eq!(f.route(), vec![GOAL_NODE, NEXT_NODE]);
    assert_eq!(f.blend(), 0);
}

#[test]
fn a_unit_out_of_physical_interaction_does_nothing() {
    if no_tables() {
        return;
    }
    owner_flagged(bits().disable_physical());
}

#[test]
fn a_unit_flagged_as_an_obstacle_does_nothing() {
    if no_tables() {
        return;
    }
    owner_flagged(bits().avoidance_as_obstacle());
}

#[test]
fn neighbours_that_take_no_part_are_skipped() {
    if no_tables() {
        return;
    }
    let mut f = Avoid::new();
    f.component.route = Route::of(&[GOAL_NODE, NEXT_NODE]);
    let ghost = f.obstacle(2, 3750, 10750);
    f.entity(ghost).flags = bits().disable_physical();
    f.run(&[ghost]);
    assert_eq!(f.route(), vec![GOAL_NODE, NEXT_NODE]);
    assert_eq!(f.blend(), 0);

    let mut f = Avoid::new();
    f.component.route = Route::of(&[GOAL_NODE, NEXT_NODE]);
    let refuses = f.obstacle(2, 3750, 10750);
    f.queries.neighbour_contact.insert(refuses, 0);
    f.run(&[refuses]);
    assert_eq!(f.route(), vec![GOAL_NODE, NEXT_NODE]);
    assert_eq!(f.blend(), 0);
}

#[test]
fn the_two_height_layers_do_not_see_each_other() {
    if no_tables() {
        return;
    }
    let mut f = Avoid::new();
    f.component.route = Route::of(&[NEXT_NODE]);
    let flyer = f.mover(2, 3400, 10400, (0, -256), states::MOVING);
    f.entity(flyer).z = 700;
    f.run(&[flyer]);
    assert_eq!(f.blend(), 0);
}

#[test]
fn a_unit_standing_alone_keeps_its_blend() {
    if no_tables() {
        return;
    }
    let mut f = Avoid::new();
    f.component.route = Route::of(&[NEXT_NODE]);
    f.run(&[]);
    assert_eq!(f.route(), vec![NEXT_NODE]);
    assert_eq!(f.blend(), 0);
}

#[test]
fn the_unit_itself_is_skipped() {
    if no_tables() {
        return;
    }
    let mut f = Avoid::new();
    f.component.route = Route::of(&[NEXT_NODE]);
    let owner = f.owner;
    f.run(&[owner]);
    assert_eq!(f.blend(), 0);
}
