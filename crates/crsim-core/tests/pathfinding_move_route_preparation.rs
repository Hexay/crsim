//! Pathfinding/move: route preparation (destination choice, cached-route gate, replan).

#[path = "pathfinding_move_stub/mod.rs"]
mod stub;

use std::sync::Arc;

use crsim_core::pathfinding::grid::cell_grid::CellGrid;
use crsim_core::pathfinding::grid::pathfinding_globals::PATHFINDING_BUILDING_COST;
use crsim_core::pathfinding::grid::route::Route;
use crsim_core::pathfinding::grid::tile_map::{CELL_UNITS, TileMap};
use crsim_core::pathfinding::grid_entities::{EntityRef, GridArena};
use crsim_core::pathfinding::grid_entity::GridEntity;
use crsim_core::pathfinding::grid_entity_state as states;
use crsim_core::pathfinding::r#move::movement_chain::MovementChain;
use crsim_core::pathfinding::r#move::movement_config::MovementConfig;
use crsim_core::pathfinding::r#move::movement_globals::MovementGlobals;
use crsim_core::pathfinding::r#move::movement_state::MovementState;
use crsim_core::pathfinding::r#move::reference_point::ReferencePoint;
use stub::StubMovementQueries;

const WIDTH: i32 = 36;
/// The left lane's goal cell, column 6 row 48, packed the way the endpoint scan answers.
const LEFT_GOAL_PACKED: i32 = (6 << 16) | 48;
const LEFT_GOAL_NODE: i32 = 48 * WIDTH + 6;
const TOWER: ReferencePoint = ReferencePoint { x: 3500, y: 25500 };

struct Fixture {
    component: MovementState,
    arena: GridArena,
    owner: EntityRef,
    queries: StubMovementQueries,
    grid: CellGrid,
}

fn fixture() -> Fixture {
    let mut arena = GridArena::default();
    let owner = arena.push(GridEntity {
        x: 3500,
        y: 10000,
        state: states::MOVING,
        ..GridEntity::default()
    });
    Fixture {
        component: MovementState::for_side(0, 3500, 10000),
        arena,
        owner,
        queries: StubMovementQueries {
            endpoint: LEFT_GOAL_PACKED,
            ..StubMovementQueries::default()
        },
        grid: CellGrid::new(
            Arc::new(TileMap::standard_1v1().clone()),
            true,
            PATHFINDING_BUILDING_COST,
        ),
    }
}

/// Runs route preparation through a chain over `reference`; answers the chain's markers.
fn prepare(f: &mut Fixture, reference: Option<ReferencePoint>) -> Vec<String> {
    let config = MovementConfig::for_ground_unit();
    let globals = MovementGlobals::for_standard_arena(WIDTH);
    let mut chain =
        MovementChain::with_others(&f.grid, &config, &globals, reference.as_ref(), Vec::new());
    chain.prepare_route(&mut f.component, &mut f.arena, f.owner, &mut f.queries);
    chain.markers().to_vec()
}

fn markers(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| n.to_string()).collect()
}

#[test]
fn a_unit_without_a_route_searches_from_its_own_cell_to_the_endpoint() {
    let mut f = fixture();
    f.queries.search_result = Route::of(&[LEFT_GOAL_NODE, 47 * WIDTH + 7, 46 * WIDTH + 7]);

    let seen = prepare(&mut f, Some(TOWER));

    assert_eq!(f.queries.searches, vec![[7, 20, 6, 48, 1]]);
    assert_eq!(
        f.component.route.to_array(),
        vec![LEFT_GOAL_NODE, 47 * WIDTH + 7, 46 * WIDTH + 7]
    );
    assert_eq!(
        seen,
        markers(&[
            "endpoint",
            "owner_side",
            "ground",
            "search",
            "search_notify",
            "search_stats",
            "farther",
            "direction_init",
        ])
    );
}

#[test]
fn adjacent_duplicates_and_a_leading_placeholder_are_dropped() {
    let mut f = fixture();
    f.queries.search_result = Route::of(&[
        -1,
        LEFT_GOAL_NODE,
        LEFT_GOAL_NODE,
        47 * WIDTH + 7,
        47 * WIDTH + 7,
    ]);

    prepare(&mut f, Some(TOWER));

    assert_eq!(
        f.component.route.to_array(),
        vec![LEFT_GOAL_NODE, 47 * WIDTH + 7]
    );
}

#[test]
fn a_route_whose_goal_still_matches_is_reused_without_searching() {
    let mut f = fixture();
    f.component.route = Route::of(&[LEFT_GOAL_NODE, 47 * WIDTH + 7]);

    let seen = prepare(&mut f, Some(TOWER));

    assert!(f.queries.searches.is_empty());
    assert_eq!(
        f.component.route.to_array(),
        vec![LEFT_GOAL_NODE, 47 * WIDTH + 7]
    );
    assert_eq!(seen, markers(&["endpoint", "owner_side", "ground"]));
}

#[test]
fn a_changed_goal_replans() {
    let mut f = fixture();
    f.component.route = Route::of(&[LEFT_GOAL_NODE + 1, 47 * WIDTH + 7]);
    f.queries.search_result = Route::of(&[LEFT_GOAL_NODE, 47 * WIDTH + 7]);

    prepare(&mut f, Some(TOWER));

    assert_eq!(f.queries.searches.len(), 1);
    assert_eq!(
        f.component.route.to_array(),
        vec![LEFT_GOAL_NODE, 47 * WIDTH + 7]
    );
}

#[test]
fn a_changed_overlay_replans_but_keeps_the_old_route_when_neither_is_affected() {
    let mut f = fixture();
    f.component.route = Route::of(&[LEFT_GOAL_NODE, 47 * WIDTH + 7]);
    f.grid.change_flags[0] = 1;
    f.queries.search_result = Route::of(&[LEFT_GOAL_NODE, 46 * WIDTH + 7]);

    prepare(&mut f, Some(TOWER));

    assert_eq!(f.queries.searches.len(), 1);
    assert_eq!(
        f.component.route.to_array(),
        vec![LEFT_GOAL_NODE, 47 * WIDTH + 7]
    );
}

#[test]
fn an_old_route_crossing_a_newly_occupied_cell_is_replaced() {
    let mut f = fixture();
    f.component.route = Route::of(&[LEFT_GOAL_NODE, 47 * WIDTH + 7]);
    f.grid.change_flags[0] = 1;
    f.grid.current[(47 * WIDTH + 7) as usize] = PATHFINDING_BUILDING_COST;
    f.queries.search_result = Route::of(&[LEFT_GOAL_NODE, 46 * WIDTH + 7]);

    prepare(&mut f, Some(TOWER));

    assert_eq!(
        f.component.route.to_array(),
        vec![LEFT_GOAL_NODE, 46 * WIDTH + 7]
    );
}

#[test]
fn a_flying_unit_gets_a_single_node_route_without_searching() {
    let mut f = fixture();
    f.queries.ground = 0;

    let seen = prepare(&mut f, Some(TOWER));

    assert!(f.queries.searches.is_empty());
    assert_eq!(f.component.route.to_array(), vec![LEFT_GOAL_NODE]);
    assert_eq!(
        seen,
        markers(&["endpoint", "owner_side", "ground", "direction_init"])
    );
}

#[test]
fn an_explicit_destination_skips_the_endpoint_scan() {
    let mut f = fixture();
    f.component.explicit_x = 3500;
    f.component.explicit_y = 25500;
    f.queries.search_result = Route::of(&[LEFT_GOAL_NODE]);

    let seen = prepare(&mut f, Some(TOWER));

    assert_eq!(f.queries.searches[0], [7, 20, 7, 51, 1]);
    assert!(!seen.iter().any(|m| m == "endpoint"));
}

#[test]
fn an_endpoint_scan_that_found_nothing_falls_back_to_the_reference_position() {
    let mut f = fixture();
    f.queries.endpoint = -1;
    f.queries.search_result = Route::of(&[LEFT_GOAL_NODE]);

    prepare(&mut f, Some(TOWER));

    assert_eq!(f.queries.searches, vec![[7, 20, 3500, 25500, 1]]);
}

#[test]
fn a_unit_with_no_reference_and_no_forced_destination_keeps_what_it_has() {
    let mut f = fixture();
    f.component.route = Route::of(&[LEFT_GOAL_NODE, 47 * WIDTH + 7]);

    let seen = prepare(&mut f, None);

    assert!(f.queries.searches.is_empty());
    assert_eq!(
        f.component.route.to_array(),
        vec![LEFT_GOAL_NODE, 47 * WIDTH + 7]
    );
    assert_eq!(seen, markers(&["game_mode_goal"]));
}

#[test]
fn a_forced_destination_is_routed_to_like_any_other() {
    let mut f = fixture();
    f.queries.game_mode_goal = LEFT_GOAL_PACKED;
    f.queries.search_result = Route::of(&[LEFT_GOAL_NODE]);

    let seen = prepare(&mut f, None);

    assert_eq!(f.queries.searches[0], [7, 20, 6, 48, 1]);
    assert!(!seen.iter().any(|m| m == "farther"));
}

#[test]
fn a_route_that_leads_past_the_reference_sets_the_route_leads_away_bit() {
    let mut f = fixture();
    f.queries.search_result = Route::of(&[LEFT_GOAL_NODE, 47 * WIDTH + 7]);
    f.queries.farther = 1;

    prepare(&mut f, Some(TOWER));

    assert_eq!(f.component.route_leads_away, 1);
}

#[test]
fn the_cell_unit_is_what_turns_a_world_position_into_a_cell() {
    assert_eq!(CELL_UNITS, 500);
}
