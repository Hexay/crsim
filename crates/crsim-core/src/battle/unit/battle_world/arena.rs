//! Putting an entity into the arena, and the world as the arena and view host
//! (`GridEntities`, `TargetViews`, `FollowedObjects`, `UnitStates`) over the slots' own views.
//! The typed slot accessors are in `slots.rs`.

use super::{BattleWorld, Slot};
use crate::battle::unit::character_entity;
use crate::battle::unit::world_entity;
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::grid_entity::GridEntity;
use crate::pathfinding::grid_unit_state::{GridUnitState, UnitStates};
use crate::pathfinding::state::followed_object::FollowedObjects;
use crate::pathfinding::target::target_view::{TargetView, TargetViews};
use crate::pathfinding::target::targeting_state::TargetingState;

impl BattleWorld {
    /// Puts an entity into a fresh slot; the holder has not been handed it yet.
    pub fn push(&mut self, slot: Slot) -> EntityRef {
        let handle = EntityRef(u32::try_from(self.slots.len()).expect("arena below u32::MAX"));
        self.slots.push(slot);
        handle
    }
}

/// A world entity's view, or an area effect's own (`AreaEffectEntity.view`). Gotcha: a projectile
/// or action owner has no view; a projectile's asker view is built per query (`AskerViews`).
fn slot_view(slots: &[Slot], entity: EntityRef) -> &GridEntity {
    match &slots[entity.index()] {
        Slot::AreaEffect(a) => &a.view,
        Slot::Tower(t) => &t.entity.view,
        Slot::Character(c) => &c.entity.view,
        _ => panic!("entity {entity:?} has no view of its own (a projectile's is AskerViews')"),
    }
}

/// The slots' views read-only, for a call that also holds a world field `&mut` (the grid).
pub(super) struct SlotViews<'a>(pub &'a [Slot]);

impl GridEntities for SlotViews<'_> {
    fn grid(&self, entity: EntityRef) -> &GridEntity {
        slot_view(self.0, entity)
    }

    fn grid_mut(&mut self, _entity: EntityRef) -> &mut GridEntity {
        unreachable!("SlotViews only reads the views")
    }
}

impl GridEntities for BattleWorld {
    fn grid(&self, entity: EntityRef) -> &GridEntity {
        slot_view(&self.slots, entity)
    }

    fn grid_mut(&mut self, entity: EntityRef) -> &mut GridEntity {
        match self.slot_mut(entity) {
            Slot::AreaEffect(a) => &mut a.view,
            Slot::Tower(t) => &mut t.entity.view,
            Slot::Character(c) => &mut c.entity.view,
            _ => panic!("entity {entity:?} has no view of its own (a projectile's is AskerViews')"),
        }
    }

    fn beside_building_answer(&self, entity: EntityRef) -> bool {
        self.as_ch(entity).is_some() && character_entity::beside_building_answer(self, entity)
    }
}

impl FollowedObjects for BattleWorld {
    fn followed_x(&self, object: EntityRef) -> i32 {
        match self.slot(object) {
            Slot::Projectile(p) => p.x,
            _ => self.grid(object).x,
        }
    }

    fn followed_y(&self, object: EntityRef) -> i32 {
        match self.slot(object) {
            Slot::Projectile(p) => p.y,
            _ => self.grid(object).y,
        }
    }
}

/// The views' installed callbacks: a character's acceptance (`CharacterEntity::accepts`) and the
/// targeting reference listener (`WorldEntity.referenceStored`). A route preparer is per visit, so
/// `prepare_route` stays the default here; `combat_gate::WorldViews` adds it.
impl TargetViews for BattleWorld {
    fn view(&self, entity: EntityRef) -> &TargetView {
        &self.we(entity).target_view
    }

    fn view_mut(&mut self, entity: EntityRef) -> &mut TargetView {
        &mut self.we_mut(entity).target_view
    }

    fn accepts_host(&self, entity: EntityRef, asker: Option<EntityRef>, area_query: bool) -> bool {
        match self.slot(entity) {
            Slot::Character(_) => character_entity::accepts(self, entity, asker, area_query),
            _ => true,
        }
    }

    fn reference_stored(&mut self, t: &mut TargetingState, reference: Option<EntityRef>) {
        world_entity::reference_stored(self, t.owner, reference);
    }
}

/// `world::unitStateOf` (BattleWorld.unitStateOf :1351).
impl UnitStates for BattleWorld {
    fn unit_state_of(&self, entity: EntityRef) -> Option<&GridUnitState> {
        BattleWorld::unit_state_of(self, entity)
    }
}
