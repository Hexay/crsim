//! RouteSearchTest: heuristics, counters and tie-breaking.

use crsim_core::pathfinding::grid::cell_cost_field;
use crsim_core::pathfinding::grid::cell_costs::CellCosts;
use crsim_core::pathfinding::grid::pathfinding_globals as globals;
use crsim_core::pathfinding::grid::route_search::{self, Buffers};
use crsim_core::pathfinding::grid::route_search_result::RouteSearchResult;
use crsim_core::pathfinding::grid_entity_state::MOVING;

/// Four by six; several open nodes share a priority, so the heap's tie-breaking decides the route.
#[rustfmt::skip]
pub const TIE_FIELD: [i32; 24] = [
    5, 5, 5, 100,
    7, 5, 100, 5,
    7, 7, 5, 5,
    100, 7, 7, 5,
    100, 5, 5, 7,
    7, 5, 7, 5,
];

pub fn tie_search(refresh: bool, reopen: bool, budget: i32) -> RouteSearchResult {
    route_search::search(
        4, 6, &TIE_FIELD, 0, 23, 1, 5, false, refresh, reopen, budget,
    )
}

pub fn standard_search(
    field: &[i32],
    start: i32,
    goal: i32,
    buffers: &mut Buffers,
) -> RouteSearchResult {
    route_search::search_with_buffers(
        36,
        64,
        field,
        start,
        goal,
        globals::PATHFINDING_HEURISTIC_METHOD,
        globals::PATHFINDING_DEFAULTHEURISTIC_COST,
        !globals::NEW_PATHFINDING_CODE,
        globals::PATHFINDING_REFRESH_OPENNODES,
        globals::PATHFINDING_REOPEN_CLOSEDNODES,
        0,
        buffers,
    )
}

pub fn cells(result: &RouteSearchResult, width: i32) -> Vec<String> {
    result
        .route
        .to_array()
        .iter()
        .map(|node| format!("({},{})", node % width, node / width))
        .collect()
}

#[test]
fn combines_the_axes_according_to_the_heuristic_method() {
    assert_eq!(route_search::heuristic(3, 4, 1, false), 52);
    assert_eq!(route_search::heuristic(3, 4, 2, false), 52);
    assert_eq!(route_search::heuristic(3, 4, 0, false), 40);
    assert_eq!(route_search::heuristic(3, 4, 3, false), 50);
}

#[test]
fn the_accumulated_mode_always_uses_the_longer_axis_alone() {
    assert_eq!(route_search::heuristic(3, 4, 1, true), 40);
    assert_eq!(route_search::heuristic(3, 4, 3, true), 40);
}

#[test]
fn treats_the_axes_as_distances_regardless_of_sign() {
    assert_eq!(route_search::heuristic(-3, -4, 1, false), 52);
    assert_eq!(route_search::heuristic(-3, -4, 3, false), 50);
}

#[test]
#[should_panic(expected = "Unknown heuristic method: 4")]
fn rejects_a_heuristic_method_it_does_not_know() {
    route_search::heuristic(1, 1, 4, false);
}

/// Only a sift-down that examines the right child first produces this route; a conventional heap
/// walks through (3,4) and (3,3) instead.
#[test]
fn breaks_priority_ties_the_same_way_the_standard_game_does() {
    let result = tie_search(true, false, 0);
    assert_eq!(result.route.to_array(), [23, 18, 14, 10, 5]);
    assert_eq!(
        cells(&result, 4),
        ["(3,5)", "(2,4)", "(2,3)", "(2,2)", "(1,1)"]
    );
    assert_eq!(result.counters, [20, 3, 0, 13]);
}

#[test]
fn leaving_open_nodes_alone_changes_the_route_and_drops_the_refresh_count() {
    let result = tie_search(false, false, 0);
    assert_eq!(result.route.to_array(), [23, 19, 15, 10, 5]);
    assert_eq!(result.counters, [19, 0, 0, 12]);
}

#[test]
fn reopening_closed_nodes_changes_nothing_when_none_would_be_reopened() {
    let result = tie_search(true, true, 0);
    assert_eq!(result.route.to_array(), [23, 18, 14, 10, 5]);
    assert_eq!(result.counters, [20, 3, 0, 13]);
}

#[test]
fn the_accumulated_mode_carries_the_weighted_cost_into_the_next_step() {
    let result = route_search::search(4, 6, &TIE_FIELD, 0, 23, 1, 5, true, true, false, 0);
    assert_eq!(result.route.to_array(), [23, 18, 14, 10, 5]);
    assert_eq!(result.counters, [23, 5, 0, 10]);
}

#[test]
fn the_straight_line_heuristic_visits_a_different_set_of_nodes() {
    let result = route_search::search(4, 6, &TIE_FIELD, 0, 23, 3, 5, false, true, false, 0);
    assert_eq!(result.route.to_array(), [23, 18, 14, 10, 5]);
    assert_eq!(result.counters, [21, 6, 0, 13]);
}

#[test]
fn a_positive_budget_stops_the_search_and_leaves_no_route() {
    let result = tie_search(true, false, 3);
    assert!(result.route.is_empty());
    assert_eq!(result.counters, [15, 0, 0, 12]);
    assert_eq!(result.remaining_budget, 0);
}

#[test]
fn a_budget_of_zero_is_unlimited() {
    assert_eq!(tie_search(true, false, 0).remaining_budget, 0);
    assert_eq!(tie_search(true, false, -5).remaining_budget, -5);
}

#[test]
fn a_start_with_nowhere_to_go_keeps_itself_as_the_route() {
    let result = route_search::search(1, 1, &[7], 0, 0, 1, 5, false, true, false, 0);
    assert_eq!(result.route.to_array(), [0]);
    assert_eq!(result.counters, [0, 0, 0, 0]);
}

#[test]
fn an_unreachable_goal_leaves_an_empty_route() {
    #[rustfmt::skip]
    let split = [
        7, -1, 7,
        7, -1, 7,
        7, -1, 7,
    ];
    let result = route_search::search(3, 3, &split, 0, 2, 1, 5, false, true, false, 0);
    assert!(result.route.is_empty());
    assert_eq!(result.counters, [2, 0, 0, 1]);
}

#[test]
fn walks_the_left_lane_to_the_enemy_princess_tower_on_the_standard_arena() {
    let grid = super::standard_grid();
    let field = cell_cost_field::cost_field(&grid, &CellCosts::standard(), MOVING, 1, false, false);
    let result = standard_search(&field, 20 * 36 + 7, 48 * 36 + 6, &mut Buffers::new());

    assert_eq!(result.route.size(), 28);
    assert_eq!(result.route.get(0), 48 * 36 + 6);
    assert_eq!(result.route.last(), 21 * 36 + 7);
    let cells = cells(&result, 36);
    assert_eq!(cells[..3], ["(6,48)", "(7,47)", "(7,46)"]);
    assert_eq!(cells[cells.len() - 2..], ["(7,22)", "(7,21)"]);
    for i in 0..result.route.size() {
        let node = result.route.get(i);
        let row = node / 36;
        if (30..=33).contains(&row) {
            assert!((6..=7).contains(&(node % 36)), "node {node}");
        }
    }
    assert_eq!(result.counters, [121, 0, 0, 66]);
}
