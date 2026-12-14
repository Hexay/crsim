//! RouteSearchWrapperTest, plus GridSearchService over the same left-lane query.

use crsim_core::pathfinding::grid::cell_cost_field;
use crsim_core::pathfinding::grid::cell_costs::CellCosts;
use crsim_core::pathfinding::grid::grid_search_service;
use crsim_core::pathfinding::grid::route_search_wrapper::{Nodes, search_wrapper, start_is_valid};
use crsim_core::pathfinding::grid_entity_state::MOVING;

const WIDTH: i32 = 6;
const HEIGHT: i32 = 6;

/// Six by six with the bottom-right two by two block rejected.
fn field(col: i32, row: i32) -> i32 {
    if col < 0 || row < 0 || col >= WIDTH || row >= HEIGHT {
        return -1;
    }
    if col >= 4 && row >= 4 { -1 } else { 7 }
}

#[test]
fn converts_both_cells_to_nodes_when_the_goal_is_usable() {
    let nodes = search_wrapper(WIDTH, HEIGHT, &field, 0, 0, 3, 3, 1).expect("nodes");
    assert_eq!(nodes.start_node, 0);
    assert_eq!(nodes.goal_node, 3 * WIDTH + 3);
}

#[test]
fn moves_a_rejected_goal_to_the_nearest_usable_cell_in_the_window() {
    let nodes = search_wrapper(WIDTH, HEIGHT, &field, 0, 0, 5, 5, 1).expect("nodes");
    assert_eq!(nodes.start_node, 0);
    assert_eq!(nodes.goal_node, 23);
    assert_eq!(nodes.goal_node % WIDTH, 5);
    assert_eq!(nodes.goal_node / WIDTH, 3);
}

#[test]
fn leaves_a_rejected_goal_alone_when_adjustment_is_not_asked() {
    assert_eq!(search_wrapper(WIDTH, HEIGHT, &field, 0, 0, 5, 5, 0), None);
}

#[test]
fn gives_up_when_no_cell_in_the_window_is_usable() {
    let nothing = |_: i32, _: i32| -1;
    assert_eq!(search_wrapper(WIDTH, HEIGHT, &nothing, 0, 0, 5, 5, 1), None);
}

#[test]
fn gives_up_on_a_start_outside_the_map() {
    assert_eq!(search_wrapper(WIDTH, HEIGHT, &field, -1, 0, 3, 3, 1), None);
}

#[test]
fn accepts_any_start_cell_inside_the_map_by_default() {
    assert!(start_is_valid(WIDTH, HEIGHT, 0, 0, 0, None, false));
    assert!(start_is_valid(WIDTH, HEIGHT, 5, 5, 0, None, false));
    assert!(!start_is_valid(WIDTH, HEIGHT, 6, 0, 0, None, false));
    assert!(!start_is_valid(WIDTH, HEIGHT, 0, -1, 0, None, false));
}

#[test]
fn a_set_flag_makes_the_start_cells_water_bit_reject_it() {
    let wet = |_: i32, _: i32| 1;
    let dry = |_: i32, _: i32| 0;
    assert!(!start_is_valid(WIDTH, HEIGHT, 1, 1, 1, Some(&wet), false));
    assert!(start_is_valid(WIDTH, HEIGHT, 1, 1, 1, Some(&dry), false));
}

#[test]
fn the_shortcut_accepts_the_start_before_the_water_bit_is_read() {
    let wet = |_: i32, _: i32| 1;
    assert!(start_is_valid(WIDTH, HEIGHT, 1, 1, 1, Some(&wet), true));
}

#[test]
fn converts_the_standard_arenas_left_lane_query() {
    let grid = super::standard_grid();
    let lookup =
        cell_cost_field::cost_lookup(&grid, &CellCosts::standard(), MOVING, 1, false, false);
    let nodes = search_wrapper(36, 64, &lookup, 7, 20, 6, 48, 1);
    assert_eq!(
        nodes,
        Some(Nodes {
            start_node: 727,
            goal_node: 1734
        })
    );
}

/// The whole query in the grid's own buffers answers as the bare search (28 cells, see search.rs).
#[test]
fn the_grid_search_service_routes_the_left_lane_query() {
    let mut grid = super::standard_grid();
    let costs = CellCosts::standard();
    for _ in 0..2 {
        let result = grid_search_service::search(
            &mut grid, &costs, MOVING, 1, false, false, 7, 20, 6, 48, 1,
        );
        assert_eq!(result.route.size(), 28);
        assert_eq!(result.route.get(0), 1734);
        assert_eq!(result.counters, [121, 0, 0, 66]);
    }
    let none =
        grid_search_service::route(&mut grid, &costs, MOVING, 1, false, false, -1, 0, 6, 48, 1);
    assert!(none.is_empty());
}
