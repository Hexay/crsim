//! EntityStateVisitTest's state-setter and resume-helper cases.

use crsim_core::pathfinding::grid_entities::{EntityRef, GridArena, GridEntities};
use crsim_core::pathfinding::grid_entity::GridEntity;
use crsim_core::pathfinding::grid_entity_state as st;
use crsim_core::pathfinding::state::resume_helper;
use crsim_core::pathfinding::state::state_queries::StateQueries;
use crsim_core::pathfinding::state::state_setter::{self, StateSetter};
use crsim_core::pathfinding::state::state_visit_config::StateVisitConfig;

fn unit(state: i32, deploy_countdown: i32) -> (GridArena, EntityRef) {
    let mut w = GridArena::default();
    let entity = w.push(GridEntity {
        x: 3500,
        y: 10000,
        dir_y: 256,
        movement_active: true,
        state,
        deploy_countdown,
        ..GridEntity::default()
    });
    (w, entity)
}

fn resume(w: &mut GridArena, entity: EntityRef, queries: &StateQueries) {
    let mut calls = Vec::new();
    resume_helper::resume(
        w,
        entity,
        &StateVisitConfig::for_ground_unit(1000),
        queries,
        &mut calls,
        &mut state_setter::direct(),
    );
}

#[test]
fn the_state_setter_refuses_everything_but_the_three_allowed_states_while_deploying() {
    let (mut w, e) = unit(st::DEPLOYING, 500);
    let mut setter = state_setter::guarded();
    setter.set_state(&mut w, e, st::ATTACKING);
    assert_eq!(w.grid(e).state, st::DEPLOYING);
    setter.set_state(&mut w, e, st::CLONE_SETUP);
    assert_eq!(w.grid(e).state, st::CLONE_SETUP);
}

#[test]
fn the_state_setter_applies_every_request_once_the_deploy_countdown_has_run() {
    let (mut w, e) = unit(st::DEPLOYING, 0);
    state_setter::guarded().set_state(&mut w, e, st::ATTACKING);
    assert_eq!(w.grid(e).state, st::ATTACKING);
}

#[test]
fn a_dropped_reference_resumes_into_movement() {
    let (mut w, e) = unit(st::ATTACKING, 1000);
    resume(&mut w, e, &StateQueries::for_unit_with_route(0));
    assert_eq!(w.grid(e).state, st::MOVING);
}

#[test]
fn a_unit_that_may_not_route_resumes_into_standing() {
    let (mut w, e) = unit(st::ATTACKING, 1000);
    resume(
        &mut w,
        e,
        &StateQueries::for_unit_with_route(0).with_may_hold_route(false),
    );
    assert_eq!(w.grid(e).state, st::STANDING);
}

#[test]
fn a_morphing_unit_is_never_resumed() {
    let (mut w, e) = unit(st::MORPHING, 1000);
    resume(&mut w, e, &StateQueries::for_unit_with_route(0));
    assert_eq!(w.grid(e).state, st::MORPHING);
}
