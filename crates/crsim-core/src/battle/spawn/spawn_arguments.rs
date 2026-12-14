//! What one spawn of characters is asked to make: the record SpawnPerform builds and
//! CharacterSpawns.spawnCharacters reads.

use std::sync::Arc;

use crate::battle::action::action_ref::ActionRef;
use crate::battle::unit::unit_data::UnitData;
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug)]
pub struct SpawnArguments {
    pub configuration: Arc<UnitData>,
    pub x: i32,
    pub y: i32,
    pub count: i32,
    /// The SpawnObject's entity (`SpawnObject::entity`), read back as a SpawnHost.
    pub source: Option<EntityRef>,
    pub no_offset: bool,
    pub radius: i32,
    pub deploy_time_ms: i32,
    pub morph: bool,
    pub const_priority: bool,
    pub death_spawn: bool,
    pub ignore_effects: bool,
    pub enemy: bool,
    pub level: i32,
    pub use_deploy: bool,
    pub action: Option<ActionRef>,
    pub spawn_pushback: bool,
    pub prestige: i32,
}
