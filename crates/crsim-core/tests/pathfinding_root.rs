//! Pathfinding root: GridMovementQueries (search parity with GridSearchService, neighbour
//! states, the grid movement answers) and IndexNeighbourQuery over the spatial index.
//! The grid state setter is in pathfinding_root_setter.rs.

#[path = "pathfinding_move_stub/mod.rs"]
mod stub;
#[path = "pathfinding_move_support/mod.rs"]
mod support;

use std::collections::BTreeMap;

use crsim_core::pathfinding::grid::cell_costs::CellCosts;
use crsim_core::pathfinding::grid::grid_search_service;
use crsim_core::pathfinding::grid::route_search::Buffers;
use crsim_core::pathfinding::grid_entities::{EntityRef, GridArena};
use crsim_core::pathfinding::grid_entity::GridEntity;
use crsim_core::pathfinding::grid_entity_state as states;
use crsim_core::pathfinding::grid_movement_queries::GridMovementQueries;
use crsim_core::pathfinding::grid_unit_state::{GridUnitState, NoUnitStates};
use crsim_core::pathfinding::index::spatial_index::{RESULT_LIST_POOL_SIZE, SpatialIndex};
use crsim_core::pathfinding::index::spatial_query::SpatialQuery;
use crsim_core::pathfinding::index_neighbour_query::IndexNeighbourQuery;
use crsim_core::pathfinding::r#move::movement_config::MovementConfig;
use crsim_core::pathfinding::r#move::movement_queries::MovementQueries;
use crsim_core::pathfinding::r#move::movement_state::MovementState;
use crsim_core::pathfinding::r#move::neighbour_query::NeighbourQuery;
use crsim_core::pathfinding::r#move::speed_config::SpeedConfig;
use crsim_core::pathfinding::state::state_timers::StateTimers;
use crsim_core::pathfinding::state::state_visit_config::StateVisitConfig;
use crsim_core::pathfinding::target::selection_chain::SelectionChain;
use crsim_core::pathfinding::target::targeting_config::TargetingConfig;
use crsim_core::pathfinding::target::targeting_state::TargetingState;
use support::{bits, no_tables, standard_grid};

const OWNER: EntityRef = EntityRef(0);

/// GridMovementAnswersTest's troop at the origin, its reference `distance` up the arena's length.
fn answers_unit(distance: Option<i32>) -> (GridArena, TargetingState) {
    let mut arena = GridArena::default();
    arena.push(GridEntity {
        flag_bits: bits(),
        collision_radius: 500,
        state: states::MOVING,
        ..GridEntity::default()
    });
    let config = TargetingConfig::for_unit(1200, 5500, 500, 1200, 700, true, true);
    let mut targeting = TargetingState::new(OWNER, config);
    targeting.movement_component_active = true;
    if let Some(distance) = distance {
        targeting.reference = Some(arena.push(GridEntity {
            flag_bits: bits(),
            y: distance,
            collision_radius: 1000,
            ..GridEntity::default()
        }));
    }
    (arena, targeting)
}

/// `answersFor(unit)`: the four-argument constructor, targeting on, no neighbour states.
fn answers<R>(
    arena: &GridArena,
    config: &MovementConfig,
    distance: Option<i32>,
    ask: impl Fn(&GridMovementQueries<'_, NoUnitStates>) -> R,
) -> R {
    let (_, mut targeting) = answers_unit(distance);
    let (grid, costs) = (standard_grid(), CellCosts::standard());
    let speed = SpeedConfig::for_ground_unit(60);
    let mut buffers = Buffers::new();
    let queries = GridMovementQueries::new(
        arena,
        OWNER,
        &mut targeting,
        config,
        &speed,
        &grid,
        &costs,
        &mut buffers,
        NoUnitStates,
        true,
    );
    ask(&queries)
}

#[test]
fn search_through_the_queries_equals_the_search_service() {
    if no_tables() {
        return;
    }
    let (arena, mut targeting) = answers_unit(None);
    let (config, costs) = (MovementConfig::for_ground_unit(), CellCosts::standard());
    let speed = SpeedConfig::for_ground_unit(60);
    let grid = standard_grid();
    let mut buffers = Buffers::new();
    let mut queries = GridMovementQueries::new(
        &arena,
        OWNER,
        &mut targeting,
        &config,
        &speed,
        &grid,
        &costs,
        &mut buffers,
        NoUnitStates,
        true,
    );
    let mut service_grid = grid.clone();
    let e = arena.entities[0].clone();
    let asks = [
        [7, 10, 6, 48, 0],
        [28, 5, 29, 45, 1],
        [7, 10, 6, 48, 0],
        [3, 30, 17, 2, 0],
    ];
    for [sc, sr, gc, gr, adjust] in asks {
        let through = queries.search(&arena, sc, sr, gc, gr, adjust);
        let service = grid_search_service::search(
            &mut service_grid,
            &costs,
            e.state,
            e.lane,
            false,
            false,
            sc,
            sr,
            gc,
            gr,
            adjust,
        );
        assert_eq!(through, service.route, "search {sc},{sr} -> {gc},{gr}");
        assert!(!through.is_empty());
    }
}

#[test]
fn a_neighbour_the_grid_drives_answers_its_blend_and_load_others_zero() {
    if no_tables() {
        return;
    }
    let (arena, mut targeting) = answers_unit(None);
    let (config, costs) = (MovementConfig::for_ground_unit(), CellCosts::standard());
    let (speed, grid) = (SpeedConfig::for_ground_unit(60), standard_grid());
    let neighbour = EntityRef(7);
    let mut state = GridUnitState {
        entity: neighbour,
        movement: MovementState::for_side(0, 0, 0),
        targeting: TargetingState::new(neighbour, TargetingConfig::default()),
        timers: StateTimers::default(),
        movement_config: config.clone(),
        speed_config: speed,
        state_config: StateVisitConfig::for_ground_unit(1000),
        selection: SelectionChain::new(64),
        view: neighbour,
    };
    state.movement.avoidance_blend = 37;
    state.targeting.special_load_pending = true;
    let store = BTreeMap::from([(neighbour, state)]);
    let mut buffers = Buffers::new();
    let queries = GridMovementQueries::new(
        &arena,
        OWNER,
        &mut targeting,
        &config,
        &speed,
        &grid,
        &costs,
        &mut buffers,
        &store,
        true,
    );
    let answer = |e| {
        let blend = queries.neighbour_avoidance_blend(e);
        (blend, queries.neighbour_special_load_pending(e))
    };
    assert_eq!(answer(neighbour), (37, 1));
    assert_eq!(answer(OWNER), (0, 0), "an entity the grid does not drive");
}

#[test]
fn a_troop_with_no_reference_is_never_in_range_of_one() {
    if no_tables() {
        return;
    }
    let (arena, _) = answers_unit(None);
    let config = MovementConfig::for_ground_unit();
    let answer = answers(&arena, &config, None, |q| q.reference_in_range(&arena));
    assert_eq!(answer, 0);
}

#[test]
fn the_answer_follows_the_attack_range() {
    if no_tables() {
        return;
    }
    let config = MovementConfig::for_ground_unit();
    for (distance, expected) in [(2700, 1), (2701, 0)] {
        let (arena, _) = answers_unit(Some(distance));
        let answer = answers(&arena, &config, Some(distance), |q| {
            q.reference_in_range(&arena)
        });
        assert_eq!(answer, expected, "{distance}");
    }
}

#[test]
fn the_special_waypoint_is_at_the_attack_range() {
    if no_tables() {
        return;
    }
    let config = MovementConfig::for_ground_unit();
    for (distance, expected) in [(5000, [0, 3300]), (0, [0, 1700])] {
        let (arena, _) = answers_unit(Some(distance));
        let answer = answers(&arena, &config, Some(distance), |q| {
            q.special_waypoint(&arena)
        });
        assert_eq!(answer, expected, "{distance}");
    }
}

#[test]
fn hovering_answers_from_the_layer() {
    if no_tables() {
        return;
    }
    let hovering =MovementConfig::for_ground_unit().with_hovering(true);
    let (mut arena, _) = answers_unit(None);
    assert_eq!(answers(&arena, &hovering, None, |q| q.hovering()), 1);
    for tag in [bits().force_is_air(), bits().force_is_ground()] {
        arena.entities[0].flags = tag;
        assert_eq!(answers(&arena, &hovering, None, |q| q.hovering()), 0);
    }
    let (arena, _) = answers_unit(None);
    let walking = MovementConfig::for_ground_unit();
    assert_eq!(answers(&arena, &walking, None, |q| q.hovering()), 0);
}

#[test]
fn the_index_neighbour_query_answers_the_plain_circle_test_and_hands_lists_back() {
    let grid = standard_grid();
    let mut arena = GridArena::default();
    for (x, y) in [(3500, 10000), (4000, 10500), (9000, 20000)] {
        let collision_radius = 500;
        arena.push(GridEntity {
            x,
            y,
            collision_radius,
            ..GridEntity::default()
        });
    }
    let mut index = SpatialIndex::new(grid.width, grid.height);
    index.rebuild(&arena, &[EntityRef(0), EntityRef(1), EntityRef(2)]);
    let circle = SpatialQuery::new(3500, 10000, 1000, 0, false, false, 0, -1);
    let expected = index.query(&arena, circle).unwrap();
    index.release(Some(&expected));
    assert_eq!(expected, vec![EntityRef(0), EntityRef(1)]);
    let mut near = IndexNeighbourQuery::new(&index);
    let ask_all = |near: &mut IndexNeighbourQuery<'_>| -> Vec<Vec<EntityRef>> {
        (0..=RESULT_LIST_POOL_SIZE)
            .map(|_| near.near(&arena, 3500, 10000, 1000))
            .collect()
    };
    for round in 0..2 {
        let answers = ask_all(&mut near);
        let (lent, past_the_pool) = answers.split_at(RESULT_LIST_POOL_SIZE as usize);
        assert!(lent.iter().all(|a| *a == expected), "round {round}");
        // Were the shared empty answer handed back, the next round's pool would hold one more.
        assert!(
            past_the_pool[0].is_empty(),
            "round {round}: the pool ran out"
        );
        for answer in answers.into_iter().rev() {
            near.release(answer);
        }
    }
}
