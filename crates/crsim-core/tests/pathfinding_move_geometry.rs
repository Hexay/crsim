//! Pathfinding/move: the grid move, the single-node route and the direction initializer.

use std::sync::Arc;

use crsim_core::pathfinding::grid::cell_grid::CellGrid;
use crsim_core::pathfinding::grid::pathfinding_globals::PATHFINDING_BUILDING_COST;
use crsim_core::pathfinding::grid::route::Route;
use crsim_core::pathfinding::grid::tile_map::TileMap;
use crsim_core::pathfinding::grid_entities::{EntityRef, GridArena};
use crsim_core::pathfinding::grid_entity::GridEntity;
use crsim_core::pathfinding::grid_entity_state as states;
use crsim_core::pathfinding::r#move::direction_initializer::direction_init;
use crsim_core::pathfinding::r#move::grid_move::grid_move;
use crsim_core::pathfinding::r#move::grid_move_entity::GridMoveEntity;
use crsim_core::pathfinding::r#move::movement_config::MovementConfig;
use crsim_core::pathfinding::r#move::movement_state::MovementState;
use crsim_core::pathfinding::r#move::reference_point::ReferencePoint;
use crsim_core::pathfinding::r#move::route_beyond_reference::route_beyond_reference;
use crsim_core::pathfinding::r#move::single_node_route;

const WIDTH: i32 = 36;
const HEIGHT: i32 = 64;

fn owner_at(x: i32, y: i32) -> (GridArena, EntityRef) {
    let mut arena = GridArena::default();
    let owner = arena.push(GridEntity {
        x,
        y,
        ..GridEntity::default()
    });
    (arena, owner)
}

// GridMoveTest

const WALKING: GridMoveEntity = GridMoveEntity {
    kind: GridMoveEntity::CHARACTER_TYPE,
    state: states::MOVING,
    air: false,
    water_permission: false,
};

const PLACING: GridMoveEntity = GridMoveEntity {
    kind: GridMoveEntity::CHARACTER_TYPE,
    state: states::DEPLOYING,
    air: false,
    water_permission: false,
};

fn step(x: i32, y: i32, dx: i32, dy: i32, entity: Option<&GridMoveEntity>) -> [i32; 2] {
    let grid = CellGrid::new(
        Arc::new(TileMap::standard_1v1().clone()),
        true,
        PATHFINDING_BUILDING_COST,
    );
    let mut position = [x, y];
    grid_move(&grid, &mut position, dx, dy, entity, 0);
    position
}

#[test]
fn an_open_step_crosses_the_cell_edge_untouched() {
    assert_eq!(step(3499, 10000, 60, 0, Some(&WALKING)), [3559, 10000]);
    assert_eq!(step(3499, 10000, 0, 60, Some(&WALKING)), [3499, 10060]);
    assert_eq!(step(3499, 10000, 0, -60, Some(&WALKING)), [3499, 9940]);
    assert_eq!(step(3499, 10000, 400, 0, Some(&WALKING)), [3899, 10000]);
}

#[test]
fn a_unit_being_placed_is_clamped_at_the_edge_of_the_water() {
    assert_eq!(step(1750, 15499, 0, 60, Some(&PLACING)), [1750, 15499]);
}

#[test]
fn an_ordinary_unit_walks_into_the_water() {
    assert_eq!(step(1750, 15499, 0, 60, Some(&WALKING)), [1750, 15559]);
}

#[test]
fn a_step_without_an_entity_is_never_blocked_by_water() {
    assert_eq!(step(1750, 15499, 0, 60, None), [1750, 15559]);
}

// SingleNodeRouteTest

#[test]
fn a_jump_sets_the_landing_cell() {
    let mut component = MovementState::for_side(0, 10092, 14092);
    component.route = Route::of(&[1250, 1214, 1178]);
    let jumper = MovementConfig::for_ground_unit().with_jump(true, 4000);
    let (arena, owner) = owner_at(10092, 14092);

    single_node_route::set(
        &mut component,
        &arena,
        owner,
        &jumper,
        13250,
        17250,
        1,
        WIDTH,
        HEIGHT,
    );

    assert_eq!(component.route, Route::of(&[1250]));
    assert_eq!(component.dash_stops_in_range, 0);
    assert_eq!(component.route_dir_x, 181);
    assert_eq!(component.route_dir_y, 181);
}

#[test]
fn a_point_off_the_grid_is_clamped() {
    let mut component = MovementState::for_side(0, 3500, 10000);
    let (arena, owner) = owner_at(3500, 10000);

    single_node_route::set(
        &mut component,
        &arena,
        owner,
        &MovementConfig::for_ground_unit(),
        -5,
        40000,
        1,
        WIDTH,
        HEIGHT,
    );

    assert_eq!(component.route, Route::of(&[(HEIGHT - 1) * WIDTH]));
    assert_eq!(component.dash_stops_in_range, 1);
}

#[test]
fn the_cell_edge_is_at_five_hundred() {
    let mut component = MovementState::for_side(0, 3500, 10000);
    let (arena, owner) = owner_at(3500, 10000);
    let config = MovementConfig::for_ground_unit();

    single_node_route::set(&mut component, &arena, owner, &config, 499, 500, 0, WIDTH, HEIGHT);

    assert_eq!(component.route, Route::of(&[WIDTH]));
    assert_eq!(component.dash_stops_in_range, 0);
}

// DirectionInitializerTest

fn left_lane_route() -> Route {
    let mut route = Route::new();
    route.add(48 * WIDTH + 6);
    for row in (21..=47).rev() {
        route.add(row * WIDTH + 7);
    }
    route
}

const TOWER: ReferencePoint = ReferencePoint { x: 3500, y: 25500 };

#[test]
fn the_direction_points_at_the_centre_of_the_next_waypoint() {
    let mut component = MovementState::for_side(0, 3500, 10000);
    component.route = left_lane_route();
    assert_eq!(component.route.size(), 28);
    let (arena, owner) = owner_at(3500, 10000);

    direction_init(&mut component, &arena, owner, WIDTH);

    assert_eq!(component.route_dir_x, 81);
    assert_eq!(component.route_dir_y, 243);
}

#[test]
fn an_empty_route_clears_the_direction() {
    let mut component = MovementState::for_side(0, 3500, 10000);
    component.route_dir_x = 81;
    component.route_dir_y = 243;
    let (arena, owner) = owner_at(3500, 10000);

    direction_init(&mut component, &arena, owner, WIDTH);

    assert_eq!(component.route_dir_x, 0);
    assert_eq!(component.route_dir_y, 0);
}

#[test]
fn a_route_that_walks_straight_at_the_tower_never_leads_away() {
    let mut component = MovementState::for_side(0, 3500, 10000);
    component.route = left_lane_route();
    let (arena, owner) = owner_at(3500, 10000);

    assert_eq!(
        route_beyond_reference(&mut component, &arena, owner, TOWER, WIDTH),
        0
    );
}

#[test]
fn a_route_of_fewer_than_two_nodes_never_leads_away() {
    let mut component = MovementState::for_side(0, 3500, 10000);
    component.route = Route::of(&[48 * WIDTH + 6]);
    let (arena, owner) = owner_at(3500, 10000);

    assert_eq!(
        route_beyond_reference(&mut component, &arena, owner, TOWER, WIDTH),
        0
    );
}

#[test]
fn a_route_leading_past_the_reference_answers_one_and_leaves_its_vector_behind() {
    let mut component = MovementState::for_side(0, 3500, 10000);
    // The unit stands one cell from the reference while the route still runs far up the arena.
    component.route = Route::of(&[48 * WIDTH + 6, 21 * WIDTH + 7]);
    let (arena, owner) = owner_at(3500, 25000);

    let answer = route_beyond_reference(&mut component, &arena, owner, TOWER, WIDTH);

    assert_eq!(answer, 1);
    assert_eq!(component.work_vector, [3750 - 3500, 10750 - 25500]);
}
