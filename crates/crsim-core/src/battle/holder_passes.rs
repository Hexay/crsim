//! The holder's once-per-tick work around the entity visits; `HolderPasses.NONE` is every default.

use crate::pathfinding::grid_entities::EntityRef;

pub trait HolderPasses {
    fn pre_pass(&mut self, _tick: i32, _snapshot: &[EntityRef]) {}

    /// After every remaining entity has been told of the removal, before any waiting one is admitted.
    fn passes_entity_removed(&mut self, _removed: EntityRef) {}

    fn after_post_hooks(&mut self) {}

    /// After a closing pending pass: drains the hits it queued and answers whether another closing pass
    /// follows (libg EntityHolder_tick 0x12b2cf0 loops the drain and the closing pass while hits remain).
    fn drain_again(&mut self) -> bool {
        false
    }

    fn post_pass(&mut self, _tick: i32) {}

    /// `entity` spawned this tick and its pending actions were not counted down.
    fn spawn_tick_countdown_skipped(&mut self, _entity: EntityRef) {}
}
