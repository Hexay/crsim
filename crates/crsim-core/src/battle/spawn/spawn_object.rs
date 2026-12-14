//! What a spawn row reads of its source: point, side, kind, prestige and level. An arena entity
//! answers it through `spawn_host::SpawnHostView`; tests answer it with plain structs.

use crate::pathfinding::grid_entities::EntityRef;

pub trait SpawnObject {
    fn x(&self) -> i32;

    fn y(&self) -> i32;

    fn side(&self) -> i32;

    fn kind(&self) -> i32;

    fn is_character(&self) -> bool;

    fn prestige(&self) -> i32;

    fn packed_level(&self) -> i32;

    /// The arena entity behind the object, which SpawnArguments' `source` keeps; None for an
    /// object that is no entity.
    fn entity(&self) -> Option<EntityRef> {
        None
    }
}
