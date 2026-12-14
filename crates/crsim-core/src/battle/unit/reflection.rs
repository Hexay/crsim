//! One reflected hit, as the reflection event reports it.

use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reflection {
    pub target: EntityRef,
    pub attacker: Option<EntityRef>,
    pub source: Option<EntityRef>,
    pub struck: EntityRef,
    pub hit_speed: i32,
    pub buff: Option<String>,
    pub buff_time_ms: i32,
    pub buff_level: i32,
    pub damage: i32,
    pub hit_points_before: i32,
    pub hit_points_after: i32,
}
