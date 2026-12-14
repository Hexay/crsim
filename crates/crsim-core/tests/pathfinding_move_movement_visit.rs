//! Pathfinding/move: the movement visit (one whole movement visit through the chain).
//! Routes and walking; the pushback and charge tests are in pathfinding_move_movement_visit_pushback.

#[path = "pathfinding_move_stub/mod.rs"]
mod stub;
#[path = "pathfinding_move_support/mod.rs"]
mod support;
#[path = "pathfinding_move_visit_fixture/mod.rs"]
mod fixture;

use crsim_core::pathfinding::grid::route::Route;
use crsim_core::pathfinding::grid_entity_state as states;
use fixture::{F, setup};
use support::WIDTH;

impl F {
    fn at(&mut self) -> (i32, i32) {
        (self.o().x, self.o().y)
    }
}

/// Column 7 row 21, centred on (3750, 10750).
const NEAR_NODE: i32 = 21 * WIDTH + 7;
/// Column 7 row 22, centred on (3750, 11250).
const NEXT_NODE: i32 = 22 * WIDTH + 7;
/// The goal cell of the left lane, column 6 row 48.
const GOAL_NODE: i32 = 48 * WIDTH + 6;

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| n.to_string()).collect()
}

fn is_subsequence(seen: &[String], wanted: &[&str]) -> bool {
    let mut it = seen.iter();
    wanted.iter().all(|w| it.any(|s| s == w))
}

#[test]
fn a_unit_without_a_route_steps_toward_its_own_position_and_stays_put() {
    let mut f = setup();
    // With no reference to head for, the empty route's waypoint is the unit's own position.
    f.queries.reference_available = 0;
    let seen = f.visit();
    assert_eq!(f.at(), (3500, 10000));
    assert_eq!(f.component.waypoint_reached, 1);
    assert_eq!(f.component.work_vector, [3500, 10000]);
    assert_eq!(f.component.move_time_ms, 50);
    assert_eq!(
        seen,
        names(&[
            "route_query",
            "avoidance_gate",
            "push_gate",
            "owner_radius",
            "owner_collides",
            "neighbour_query",
            "owner_side",
            "release",
            "speed_budget",
            "modifier_component",
            "reference_available",
            "facing_gate",
            "modifier_component",
        ])
    );
}

#[test]
fn a_unit_without_a_route_keeps_its_place_while_its_reference_is_in_range() {
    let mut f = setup();
    f.queries.reference_in_range = 1;
    f.queries.special_waypoint = [3500, 12000];
    let seen = f.visit();
    assert_eq!(f.at(), (3500, 10000));
    assert_eq!(f.component.work_vector, [3500, 10000]);
    assert!(seen.iter().any(|s| s == "reference_in_range"));
    assert!(!seen.iter().any(|s| s == "special_waypoint"));
}

#[test]
fn a_unit_without_a_route_heads_for_the_point_near_its_reference_beyond_range() {
    let mut f = setup();
    f.queries.special_waypoint = [3500, 12000];
    let seen = f.visit();
    assert_eq!(f.component.work_vector, [3500, 12000]);
    assert_eq!(f.o().x, 3500);
    assert!(f.o().y > 10000);
    assert!(is_subsequence(
        &seen,
        &["reference_available", "reference_in_range", "special_waypoint"]
    ));
}

#[test]
fn a_unit_walks_toward_its_next_waypoint_and_consumes_it_on_arrival() {
    let mut f = setup();
    f.component.route = Route::of(&[NEAR_NODE]);
    let seen = f.visit();
    assert_eq!(f.at(), (3518, 10056));
    assert_eq!(f.component.work_vector, [3750, 10750]);
    assert!(f.component.route.is_empty());
    assert_eq!((f.component.route_dir_x, f.component.route_dir_y), (0, 0));
    assert!(seen.ends_with(&names(&["facing_gate", "modifier_component", "direction_init"])));
}

#[test]
fn only_the_last_node_is_consumed_when_the_budget_allows_one_step() {
    let mut f = setup();
    f.o().y = 11000;
    f.component.route_dir_x = 0;
    f.component.route_dir_y = 256;
    f.component.route = Route::of(&[NEAR_NODE, NEXT_NODE]);
    f.visit();
    assert_eq!(f.at(), (3542, 11042));
    assert_eq!((f.o().dir_x, f.o().dir_y), (181, 181));
    assert_eq!(f.component.route.to_array(), vec![NEAR_NODE]);
}

#[test]
fn a_routing_state_asks_for_a_route_before_it_follows_it() {
    let mut f = setup();
    f.queries.route_request = 1;
    f.queries.endpoint = (6 << 16) | 48;
    f.queries.search_result = Route::of(&[GOAL_NODE, 47 * WIDTH + 7, 46 * WIDTH + 7, NEAR_NODE]);
    let seen = f.visit();
    assert_eq!(
        f.component.route.to_array(),
        vec![GOAL_NODE, 47 * WIDTH + 7, 46 * WIDTH + 7]
    );
    assert_eq!(f.at(), (3518, 10056));
    assert!(seen.starts_with(&names(&[
        "route_query",
        "endpoint",
        "owner_side",
        "ground",
        "search",
        "search_notify",
        "search_stats",
        "farther",
        "direction_init",
        "avoidance_gate",
    ])));
}

#[test]
fn an_attacking_unit_spends_no_budget_at_all() {
    let mut f = setup();
    f.o().state = states::ATTACKING;
    f.queries.speed_budget = 0;
    f.queries.facing_gate = 0;
    f.component.route = Route::of(&[NEAR_NODE]);
    f.visit();
    assert_eq!(f.at(), (3500, 10000));
    assert_eq!(f.o().dir_y, 256);
    assert_eq!(f.component.move_time_ms, 0);
}

#[test]
fn a_morphing_unit_does_nothing_at_all() {
    let mut f = setup();
    f.o().state = states::MORPHING;
    f.component.route = Route::of(&[NEAR_NODE]);
    let seen = f.visit();
    assert_eq!(f.o().x, 3500);
    assert_eq!(f.component.route.size(), 1);
    assert!(seen.is_empty());
}

#[test]
fn a_blocked_unit_replays_its_last_displacement_and_counts_the_block_down() {
    let mut f = setup();
    f.component.block_countdown = 2;
    f.component.pushback_budget = 60;
    f.component.target_x = 3250;
    f.component.target_y = 10250;
    let seen = f.visit();
    assert_eq!(f.component.block_countdown, 1);
    assert_eq!(f.component.pushback_budget, 60);
    assert_eq!(f.at(), (3458, 10042));
    assert!(!seen.iter().any(|s| s == "route_query"));
}
