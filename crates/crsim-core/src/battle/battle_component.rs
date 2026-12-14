//! One behaviour slot of an entity, visited once per holder pass. A component is the entity's
//! slot index; the world dispatches its refresh and visit on the entity's own type.

use crate::pathfinding::grid_entities::EntityRef;

pub trait BattleComponents {
    /// Runs on every pass that reaches the component, active or not.
    fn refresh_component(&mut self, _entity: EntityRef, _slot: i32) {}

    /// The component's own work for this tick; runs only while it is active.
    fn visit_component(&mut self, entity: EntityRef, slot: i32);
}
