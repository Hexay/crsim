//! Where the targeting visit's hits go. The attacker's `TargetingState` is held `&mut` by the
//! visit, so it arrives as `t` rather than being captured.

use super::targeting_state::TargetingState;
use crate::pathfinding::grid_entities::EntityRef;

pub trait HitSink {
    /// Answers true when nothing landed.
    fn hit(
        &mut self,
        t: &mut TargetingState,
        target: Option<EntityRef>,
        sequence_index: i32,
        extra_targets: i32,
        last: bool,
    ) -> bool;
}

impl<F: FnMut(&mut TargetingState, Option<EntityRef>, i32, i32, bool) -> bool> HitSink for F {
    fn hit(
        &mut self,
        t: &mut TargetingState,
        target: Option<EntityRef>,
        sequence_index: i32,
        extra_targets: i32,
        last: bool,
    ) -> bool {
        self(t, target, sequence_index, extra_targets, last)
    }
}
