//! The `Predicate<TargetView>` the default target selection is handed as its validator.

use crate::pathfinding::grid_entities::EntityRef;

pub trait TargetPredicate {
    fn test(&mut self, candidate: EntityRef) -> bool;
}

impl<F: FnMut(EntityRef) -> bool> TargetPredicate for F {
    fn test(&mut self, candidate: EntityRef) -> bool {
        self(candidate)
    }
}
