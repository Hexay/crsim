//! The entity a unit rides on, with that unit's share of the placement arc.

use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AttachedParent {
    pub entity: EntityRef,
    pub share_angle: i32,
}
