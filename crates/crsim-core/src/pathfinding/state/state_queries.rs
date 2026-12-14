//! The answers the entity state visit and its resume helper pull from the rest of the simulation.
//! Value answers are `StateQueries`; callbacks are `StateHooks` methods.

use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::r#move::movement_state::MovementState;
use crate::pathfinding::state::state_timers::StateTimers;

pub const TICK_MS: i32 = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StateQueries {
    pub team: i32,
    pub may_hold_route: bool,
    pub grid_allows_route: bool,
    pub grid_route_flag: bool,
    pub has_hit_points: bool,
    pub ability_cast_active: bool,
    pub protected_from_damage: bool,
    pub protection_applies: bool,
    pub goal_row: i32,
    pub scaled_deploy_step_ms: i32,
}

impl StateQueries {
    /// `gridAllowsRoute(boolean routeFlag)`: the flag is carried but does not vary the answer.
    pub fn grid_allows_route_with(&self, _route_flag: bool) -> bool {
        self.grid_allows_route
    }

    pub fn for_unit_with_route(team: i32) -> StateQueries {
        StateQueries {
            team,
            may_hold_route: true,
            grid_allows_route: true,
            grid_route_flag: false,
            has_hit_points: true,
            ability_cast_active: false,
            protected_from_damage: false,
            protection_applies: false,
            goal_row: -1,
            scaled_deploy_step_ms: TICK_MS,
        }
    }

    pub fn with_may_hold_route(&self, value: bool) -> StateQueries {
        StateQueries {
            may_hold_route: value,
            ..*self
        }
    }
}

/// The record's `BooleanSupplier`/`Runnable` components (abilityTriggerReady, notAttacking,
/// kamikazeDrain, deployEndVisit, hide, abilityEffect, landingEnd), run where the visit reaches
/// them. The visit's own borrows of the timers and movement component are handed through.
pub trait StateHooks<W: GridEntities + ?Sized> {
    fn ability_trigger_ready(
        &mut self,
        _w: &mut W,
        _entity: EntityRef,
        _timers: &mut StateTimers,
        _movement: Option<&mut MovementState>,
    ) -> bool {
        false
    }

    fn not_attacking(
        &mut self,
        _w: &mut W,
        _entity: EntityRef,
        _timers: &mut StateTimers,
        _movement: Option<&mut MovementState>,
    ) {
    }

    fn kamikaze_drain(
        &mut self,
        _w: &mut W,
        _entity: EntityRef,
        _timers: &mut StateTimers,
        _movement: Option<&mut MovementState>,
    ) {
    }

    fn deploy_end_visit(
        &mut self,
        _w: &mut W,
        _entity: EntityRef,
        _timers: &mut StateTimers,
        _movement: Option<&mut MovementState>,
    ) {
    }

    fn hide(
        &mut self,
        _w: &mut W,
        _entity: EntityRef,
        _timers: &mut StateTimers,
        _movement: Option<&mut MovementState>,
    ) {
    }

    fn ability_effect(
        &mut self,
        _w: &mut W,
        _entity: EntityRef,
        _timers: &mut StateTimers,
        _movement: Option<&mut MovementState>,
    ) {
    }

    fn landing_end(
        &mut self,
        _w: &mut W,
        _entity: EntityRef,
        _timers: &mut StateTimers,
        _movement: Option<&mut MovementState>,
    ) {
    }

    fn cast_orientation(
        &mut self,
        _w: &mut W,
        _entity: EntityRef,
        _timers: &mut StateTimers,
        _movement: Option<&mut MovementState>,
    ) {
    }
}

/// The hooks of `forUnitWithRoute`: no ability, every section a no-op.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NoHooks;

impl<W: GridEntities + ?Sized> StateHooks<W> for NoHooks {}
