//! Arena access for pathfinding. An entity is an `EntityRef` handle into the battle's arena,
//! compared by handle, and pathfinding reads and writes entities through `GridEntities`, which the
//! battle world and the fixture tests implement.

use super::grid_entity::GridEntity;

/// One entity of the match: an index into the battle's arena, never reused.
/// `Default` (slot 0) exists only so state structs holding a ref can derive Default for take-out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EntityRef(pub u32);

impl EntityRef {
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

pub trait GridEntities {
    fn grid(&self, entity: EntityRef) -> &GridEntity;

    fn grid_mut(&mut self, entity: EntityRef) -> &mut GridEntity;

    /// The answer of the `besideBuildingQuery` supplier a battle installs on a characters-table
    /// building (CharacterEntity:656); asked only when `GridEntity::beside_building_query` is set.
    fn beside_building_answer(&self, _entity: EntityRef) -> bool {
        false
    }

    /// `GridEntity.besideAnotherBuilding()`.
    fn beside_another_building(&self, entity: EntityRef) -> bool {
        self.grid(entity).beside_building_query && self.beside_building_answer(entity)
    }
}

/// The plain arena: entity `EntityRef(i)` is `entities[i]`. Fixture tests and single-unit walks use
/// it; the battle world implements `GridEntities` over its own slots.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GridArena {
    pub entities: Vec<GridEntity>,
}

impl GridArena {
    pub fn push(&mut self, entity: GridEntity) -> EntityRef {
        let handle = EntityRef(u32::try_from(self.entities.len()).expect("arena below u32::MAX"));
        self.entities.push(entity);
        handle
    }
}

impl GridEntities for GridArena {
    fn grid(&self, entity: EntityRef) -> &GridEntity {
        &self.entities[entity.index()]
    }

    fn grid_mut(&mut self, entity: EntityRef) -> &mut GridEntity {
        &mut self.entities[entity.index()]
    }
}
