//! What a unit removed from play follows (a hooking projectile): its live position, read through
//! the arena by the `StateTimers::follow_target` handle.

use crate::pathfinding::grid_entities::{EntityRef, GridArena, GridEntities};

pub trait FollowedObjects: GridEntities {
    fn followed_x(&self, object: EntityRef) -> i32 {
        self.grid(object).x
    }

    fn followed_y(&self, object: EntityRef) -> i32 {
        self.grid(object).y
    }
}

impl FollowedObjects for GridArena {}
