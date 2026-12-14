//! The view of the moving entity the grid move consults before a step crosses into the next cell.

use super::movement_config::MovementConfig;
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::grid_entity_state as states;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GridMoveEntity {
    /// The entity type (`CHARACTER_TYPE` for characters).
    pub kind: i32,
    pub state: i32,
    pub air: bool,
    pub water_permission: bool,
}

impl GridMoveEntity {
    pub const CHARACTER_TYPE: i32 = 5;

    pub fn of(w: &impl GridEntities, entity: EntityRef, config: &MovementConfig) -> Self {
        let e = w.grid(entity);
        GridMoveEntity {
            kind: e.entity_type,
            state: e.state,
            air: e.air,
            water_permission: config.enters_water_while_spawn_pathfinding,
        }
    }

    pub fn placing(&self) -> bool {
        self.kind == GridMoveEntity::CHARACTER_TYPE && self.state == states::DEPLOYING
    }
}
