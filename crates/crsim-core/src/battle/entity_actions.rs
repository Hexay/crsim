//! The scheduled actions of one entity, as the holder tick drives them; `EntityActions.NONE` is
//! every default. The world answers for each entity by handle.

use crate::pathfinding::grid_entities::EntityRef;

pub const PHASE_POST_TICK_INIT: i32 = 1;
pub const PHASE_POST_COMPONENT_TICK: i32 = 2;
pub const PHASE_POST_GAME_OBJECT_TICK: i32 = 3;

pub trait EntityActions {
    fn actions_pending_pass(&mut self, _entity: EntityRef, _phase: i32) {}

    fn actions_run_pass(&mut self, _entity: EntityRef, _tick: i32) {}

    fn actions_end_of_tick(&mut self, _entity: EntityRef) {}

    fn actions_object_left(&mut self, _entity: EntityRef, _left_id: i32) {}

    fn actions_child_spawned(&mut self, _entity: EntityRef, _child_id: i32) {}

    /// `instigatorLeft(left.actions())`: the actions of the entity that left are `left`'s.
    fn actions_instigator_left(&mut self, _entity: EntityRef, _left: EntityRef) {}

    fn actions_leaving(&mut self, _entity: EntityRef) {}

    fn actions_released(&mut self, _entity: EntityRef) {}
}
