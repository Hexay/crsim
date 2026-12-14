//! What the targeting visit needs from outside the targeting pass; every default is the standard
//! 1v1 answer for a single-target troop. The implementor is also the arena (`TargetViews`). The
//! visit holds the unit's `TargetingState` and `MovementState` `&mut`, so an answer the battle reads
//! off them takes them as arguments (`t`, `movement`) and must not reach them through the world.

use super::target_view::TargetViews;
use super::targeting_outcome::TargetingOutcome;
use super::targeting_state::TargetingState;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::r#move::movement_state::MovementState;
use crate::pathfinding::state::state_setter::{self, StateSetter};

pub const TICK_MS: i32 = 50;

pub trait TargetingQueries: TargetViews {
    fn scale_time_step(&self, base_ms: i32) -> i32 {
        base_ms
    }

    fn time_step_ms(&self) -> i32 {
        self.scale_time_step(TICK_MS)
    }

    fn attack_timers_held(&self) -> bool {
        false
    }

    /// `stateSetter().setState(entity, newState)`: the bare interrupt guard by default.
    fn set_state(
        &mut self,
        _t: &mut TargetingState,
        _movement: Option<&mut MovementState>,
        entity: EntityRef,
        new_state: i32,
    ) {
        state_setter::guarded().set_state(self, entity, new_state);
    }

    fn has_buff_component(&self) -> bool {
        false
    }

    fn extra_target_count(&self) -> i32 {
        0
    }

    fn ability_in_progress(&self) -> bool {
        false
    }

    fn dash_range_reached(&self, _t: &TargetingState, _reference: EntityRef) -> bool {
        false
    }

    fn stops_without_target(&self, _t: &TargetingState) -> bool {
        false
    }

    fn building_keeps_attacking(&self) -> bool {
        false
    }

    fn null_target_id(&self) -> i32 {
        0
    }

    fn next_attack_sequence_step(&self, _attack_timer_ms: i32) -> i32 {
        0
    }

    /// The selector runs with the visit's own outcome, which the visit hands down as `outcome`.
    fn run_selection(
        &mut self,
        t: &mut TargetingState,
        outcome: &mut TargetingOutcome,
    ) -> Option<EntityRef>;

    /// About the reference `t` holds at the moment of the call.
    fn validate_reference(&self, t: &TargetingState, mode: i32) -> bool;

    /// `hitSink().hit(target, sequenceIndex, extraTargets, last)`; true when nothing landed.
    fn hit(
        &mut self,
        t: &mut TargetingState,
        target: Option<EntityRef>,
        sequence_index: i32,
        extra_targets: i32,
        last: bool,
    ) -> bool;

    fn on_starting_attack(&mut self, _t: &mut TargetingState) {}

    fn turn_toward(&mut self, _reference: Option<EntityRef>) {}

    #[allow(clippy::too_many_arguments)]
    fn start_dash(
        &mut self,
        _t: &mut TargetingState,
        _movement: Option<&mut MovementState>,
        _target: EntityRef,
        _x: i32,
        _y: i32,
        _radius: i32,
    ) {
    }

    fn dash_damage_index(&self, _slot: i32) -> i32 {
        0
    }

    fn dash_candidates(&mut self, _x: i32, _y: i32, _radius: i32) -> Vec<EntityRef> {
        Vec::new()
    }

    fn release_dash_candidates(&mut self, _candidates: Vec<EntityRef>) {}

    fn apply_dash_hit(
        &mut self,
        _target: EntityRef,
        _damage_index: i32,
        _vector_x: i32,
        _vector_y: i32,
    ) -> bool {
        false
    }

    fn apply_dash_pushback(
        &mut self,
        _target: EntityRef,
        _from_x: i32,
        _from_y: i32,
        _pushback: i32,
    ) {
    }

    fn multi_target(
        &mut self,
        _t: &TargetingState,
        _index: i32,
        _unique: bool,
    ) -> Option<EntityRef> {
        None
    }

    fn unique_multi_targets(&self) -> Vec<EntityRef> {
        Vec::new()
    }
}
