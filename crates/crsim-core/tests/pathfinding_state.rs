//! Behaviour of the per-tick entity visit that runs after the component passes.

use crsim_core::pathfinding::grid_entities::{EntityRef, GridArena, GridEntities};
use crsim_core::pathfinding::grid_entity::GridEntity;
use crsim_core::pathfinding::grid_entity_state as st;
use crsim_core::pathfinding::r#move::movement_state::MovementState;
use crsim_core::pathfinding::state::resume_helper::StateCalls;
use crsim_core::pathfinding::state::entity_state_visit::state_visit;
use crsim_core::pathfinding::state::state_queries::{NoHooks, StateHooks, StateQueries};
use crsim_core::pathfinding::state::state_setter;
use crsim_core::pathfinding::state::state_timers::StateTimers;
use crsim_core::pathfinding::state::state_visit_config::StateVisitConfig;
use crsim_core::pathfinding::state::state_visit_globals::StateVisitGlobals;

const DEPLOY_TIME_MS: i32 = 1000;

fn config() -> StateVisitConfig {
    StateVisitConfig::for_ground_unit(DEPLOY_TIME_MS)
}

struct Fixture {
    w: GridArena,
    entity: EntityRef,
    timers: StateTimers,
    movement: MovementState,
    chain: StateCalls,
}

impl Fixture {
    fn new() -> Fixture {
        let mut w = GridArena::default();
        let entity = w.push(GridEntity {
            side: 0,
            x: 3500,
            y: 10000,
            dir_x: 0,
            dir_y: 256,
            movement_active: true,
            state: st::DEPLOYING,
            deploy_countdown: DEPLOY_TIME_MS,
            ..GridEntity::default()
        });
        Fixture {
            w,
            entity,
            timers: StateTimers::default(),
            movement: MovementState::for_side(0, 3500, 10000),
            chain: Vec::new(),
        }
    }

    fn e(&mut self) -> &mut GridEntity {
        self.w.grid_mut(self.entity)
    }

    fn visit_with(
        &mut self,
        config: &StateVisitConfig,
        queries: &StateQueries,
        hooks: &mut impl StateHooks<GridArena>,
    ) {
        state_visit(
            &mut self.w,
            self.entity,
            &mut self.timers,
            Some(&mut self.movement),
            config,
            &StateVisitGlobals::standard(),
            queries,
            hooks,
            &mut self.chain,
            &mut state_setter::guarded(),
        );
    }

    fn visit(&mut self) {
        self.visit_with(
            &config(),
            &StateQueries::for_unit_with_route(0),
            &mut NoHooks,
        );
    }
}

#[test]
fn a_deploying_unit_holds_still_for_twenty_ticks_and_then_moves() {
    let mut f = Fixture::new();
    for tick in 0..19 {
        f.visit();
        assert_eq!(f.e().state, st::DEPLOYING, "tick {tick}");
    }
    assert_eq!(f.e().deploy_countdown, 50);
    f.visit();
    assert_eq!(f.e().deploy_countdown, 0);
    assert_eq!(f.e().state, st::MOVING);
}

#[test]
fn the_first_tick_immunity_survives_five_visits_and_clears_on_the_sixth() {
    let mut f = Fixture::new();
    f.e().state = st::MOVING;
    f.timers.spawn_immune = true;
    for (visit, expected) in [50, 100, 150, 200, 250].into_iter().enumerate() {
        f.visit();
        assert_eq!(
            f.timers.spawn_immune_elapsed_ms,
            expected,
            "visit {}",
            visit + 1
        );
        assert!(
            f.timers.spawn_immune,
            "still immune after visit {}",
            visit + 1
        );
    }
    f.visit();
    assert_eq!(f.timers.spawn_immune_elapsed_ms, 300);
    assert!(!f.timers.spawn_immune);
}

#[test]
fn a_unit_that_may_not_hold_a_route_stands_instead_of_moving() {
    let mut f = Fixture::new();
    let standing = StateQueries::for_unit_with_route(0).with_may_hold_route(false);
    for _ in 0..20 {
        f.visit_with(&config(), &standing, &mut NoHooks);
    }
    assert_eq!(f.e().state, st::STANDING);
}

#[test]
fn the_deploy_countdown_does_not_advance_the_ordinary_elapsed_time() {
    let mut f = Fixture::new();
    f.visit();
    assert_eq!(f.e().delay, 0);
}

#[test]
fn an_ordinary_state_advances_the_elapsed_time_by_one_tick() {
    let mut f = Fixture::new();
    f.e().state = st::MOVING;
    f.e().deploy_countdown = 0;
    f.visit();
    assert_eq!(f.e().delay, 50);
}

#[test]
fn a_staggered_unit_counts_down_and_then_starts_deploying() {
    let mut f = Fixture::new();
    f.e().state = st::WAITING_TO_DEPLOY;
    f.e().deploy_countdown = 0;
    f.e().delay = 100;
    f.visit();
    assert_eq!(f.e().state, st::WAITING_TO_DEPLOY);
    assert_eq!(f.e().delay, 50);
    f.visit();
    assert_eq!(f.e().state, st::DEPLOYING);
    assert_eq!(f.e().delay, 0);
}

#[test]
fn a_landed_dash_releases_the_unit_back_into_movement() {
    let mut f = Fixture::new();
    let config = StateVisitConfig {
        dash_landing_time_ms: 100,
        ..StateVisitConfig::for_ground_unit(DEPLOY_TIME_MS)
    };
    f.e().state = st::STANDING;
    f.e().deploy_countdown = 0;
    f.e().block_countdown_ms = 50;
    f.visit_with(&config, &StateQueries::for_unit_with_route(0), &mut NoHooks);
    assert_eq!(f.e().block_countdown_ms, 0);
    assert_eq!(f.e().state, st::MOVING);
}

#[test]
fn a_spawn_pathfinding_unit_that_ran_out_of_route_goes_back_to_deploying() {
    let mut f = Fixture::new();
    f.e().state = st::SPAWN_PATHFIND;
    f.e().deploy_countdown = 0;
    f.movement.explicit_x = 4000;
    f.movement.explicit_y = 11000;
    f.visit();
    assert_eq!(f.e().state, st::DEPLOYING);
    assert_eq!(f.e().x, 4000);
    assert_eq!(f.e().y, 11000);
    assert_eq!(f.e().dir_x, 0);
    assert_eq!(f.e().dir_y, 256);
    assert_eq!(f.movement.explicit_x, -1);
    assert_eq!(f.movement.explicit_y, -1);
}

#[test]
fn a_mid_match_pathfinding_unit_that_ran_out_of_route_starts_moving() {
    let mut f = Fixture::new();
    f.e().state = st::INGAME_PATHFIND;
    f.e().deploy_countdown = 0;
    f.visit();
    assert_eq!(f.e().state, st::MOVING);
    assert_eq!(f.movement.explicit_x, -1);
}

#[test]
fn a_morphing_unit_counts_its_morph_down_and_then_stands() {
    let mut f = Fixture::new();
    f.e().state = st::MORPHING;
    f.e().deploy_countdown = 0;
    f.timers.morph_countdown_ms = 50;
    f.visit();
    assert_eq!(f.e().state, st::STANDING);
}

/// A hiding row's two runs recorded in order.
#[derive(Default)]
struct HidingHooks {
    runs: Vec<String>,
}

impl StateHooks<GridArena> for HidingHooks {
    fn deploy_end_visit(
        &mut self,
        w: &mut GridArena,
        entity: EntityRef,
        _timers: &mut StateTimers,
        _movement: Option<&mut MovementState>,
    ) {
        self.runs
            .push(format!("deploy_end_visit {}", w.grid(entity).state));
    }

    fn hide(
        &mut self,
        w: &mut GridArena,
        entity: EntityRef,
        _timers: &mut StateTimers,
        _movement: Option<&mut MovementState>,
    ) {
        self.runs.push(format!("hide {}", w.grid(entity).state));
    }
}

fn hiding_queries() -> StateQueries {
    StateQueries::for_unit_with_route(0).with_may_hold_route(false)
}

#[test]
fn a_hiding_row_runs_its_targeting_visit_as_its_deploy_ends_and_its_hide_handler_from_then_on() {
    let mut f = Fixture::new();
    let hiding = config().with_hides_when_not_attacking(true);
    let mut hooks = HidingHooks::default();
    let queries = hiding_queries();
    for _ in 0..19 {
        f.visit_with(&hiding, &queries, &mut hooks);
    }
    assert!(hooks.runs.is_empty(), "nothing while it deploys");
    f.visit_with(&hiding, &queries, &mut hooks);
    // After the resume, which stands it; the hide handler reads the state the visit leaves.
    assert_eq!(hooks.runs, ["deploy_end_visit 0", "hide 0"]);
    f.visit_with(&hiding, &queries, &mut hooks);
    assert_eq!(hooks.runs, ["deploy_end_visit 0", "hide 0", "hide 0"]);
}

#[test]
fn a_row_that_does_not_hide_runs_neither() {
    let mut f = Fixture::new();
    let mut hooks = HidingHooks::default();
    let queries = hiding_queries();
    for _ in 0..25 {
        f.visit_with(&config(), &queries, &mut hooks);
    }
    assert!(hooks.runs.is_empty());
}
