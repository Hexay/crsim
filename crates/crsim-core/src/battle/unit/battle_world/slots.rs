//! The arena slot, one variant per entity kind, and the world's typed accessors by handle
//! (`if let Some(c) = w.as_ch(e)`).

use crate::battle::battle_entity::BattleEntity;
use crate::battle::projectile::projectile_entity::ProjectileEntity;
use crate::battle::unit::action_owner_entity::ActionOwnerEntity;
use crate::battle::unit::area_effect_entity::AreaEffectEntity;
use crate::battle::unit::character_entity::CharacterEntity;
use crate::battle::unit::tower_entity::TowerEntity;
use crate::battle::unit::world_entity::WorldEntity;
use crate::pathfinding::grid_entities::EntityRef;

use super::BattleWorld;

/// One arena entity. Slots are never reused, so a removed entity stays readable.
#[derive(Clone, Debug)]
pub enum Slot {
    Tower(Box<TowerEntity>),
    Character(Box<CharacterEntity>),
    Projectile(Box<ProjectileEntity>),
    AreaEffect(Box<AreaEffectEntity>),
    ActionOwner(Box<ActionOwnerEntity>),
}

impl Slot {
    pub fn base(&self) -> &BattleEntity {
        match self {
            Slot::Tower(t) => &t.entity.base,
            Slot::Character(c) => &c.entity.base,
            Slot::Projectile(p) => &p.base,
            Slot::AreaEffect(a) => &a.base,
            Slot::ActionOwner(o) => &o.base,
        }
    }

    pub fn base_mut(&mut self) -> &mut BattleEntity {
        match self {
            Slot::Tower(t) => &mut t.entity.base,
            Slot::Character(c) => &mut c.entity.base,
            Slot::Projectile(p) => &mut p.base,
            Slot::AreaEffect(a) => &mut a.base,
            Slot::ActionOwner(o) => &mut o.base,
        }
    }

    /// The WorldEntity part, for an entity that is one.
    pub fn world_entity(&self) -> Option<&WorldEntity> {
        match self {
            Slot::Tower(t) => Some(&t.entity),
            Slot::Character(c) => Some(&c.entity),
            _ => None,
        }
    }

    pub fn world_entity_mut(&mut self) -> Option<&mut WorldEntity> {
        match self {
            Slot::Tower(t) => Some(&mut t.entity),
            Slot::Character(c) => Some(&mut c.entity),
            _ => None,
        }
    }

    pub fn tower(&self) -> Option<&TowerEntity> {
        match self {
            Slot::Tower(t) => Some(t),
            _ => None,
        }
    }

    /// The entity class's simple name, as observations and refusals name it.
    pub fn class_name(&self) -> &'static str {
        match self {
            Slot::Tower(_) => "TowerEntity",
            Slot::Character(_) => "CharacterEntity",
            Slot::Projectile(_) => "ProjectileEntity",
            Slot::AreaEffect(_) => "AreaEffectEntity",
            Slot::ActionOwner(_) => "ActionOwnerEntity",
        }
    }
}

macro_rules! typed_accessors {
    ($variant:ident, $ty:ty, $get:ident, $get_mut:ident, $as:ident, $as_mut:ident, $what:literal) => {
        pub fn $as(&self, entity: EntityRef) -> Option<&$ty> {
            match &self.slots[entity.index()] {
                Slot::$variant(x) => Some(x),
                _ => None,
            }
        }

        pub fn $as_mut(&mut self, entity: EntityRef) -> Option<&mut $ty> {
            match &mut self.slots[entity.index()] {
                Slot::$variant(x) => Some(x),
                _ => None,
            }
        }

        pub fn $get(&self, entity: EntityRef) -> &$ty {
            match self.$as(entity) {
                Some(x) => x,
                None => panic!("entity {entity:?} is not {}", $what),
            }
        }

        pub fn $get_mut(&mut self, entity: EntityRef) -> &mut $ty {
            match self.$as_mut(entity) {
                Some(x) => x,
                None => panic!("entity {entity:?} is not {}", $what),
            }
        }
    };
}

impl BattleWorld {
    pub fn slot(&self, entity: EntityRef) -> &Slot {
        &self.slots[entity.index()]
    }

    pub fn slot_mut(&mut self, entity: EntityRef) -> &mut Slot {
        &mut self.slots[entity.index()]
    }

    /// Alias of `as_we`.
    pub fn world_entity(&self, entity: EntityRef) -> Option<&WorldEntity> {
        self.slots[entity.index()].world_entity()
    }

    /// Alias of `as_we_mut`.
    pub fn world_entity_mut(&mut self, entity: EntityRef) -> Option<&mut WorldEntity> {
        self.slots[entity.index()].world_entity_mut()
    }

    pub fn as_we(&self, entity: EntityRef) -> Option<&WorldEntity> {
        self.slots[entity.index()].world_entity()
    }

    pub fn as_we_mut(&mut self, entity: EntityRef) -> Option<&mut WorldEntity> {
        self.slots[entity.index()].world_entity_mut()
    }

    pub fn we(&self, entity: EntityRef) -> &WorldEntity {
        match self.as_we(entity) {
            Some(e) => e,
            None => panic!("entity {entity:?} is not a WorldEntity"),
        }
    }

    pub fn we_mut(&mut self, entity: EntityRef) -> &mut WorldEntity {
        match self.as_we_mut(entity) {
            Some(e) => e,
            None => panic!("entity {entity:?} is not a WorldEntity"),
        }
    }

    typed_accessors!(Character, CharacterEntity, ch, ch_mut, as_ch, as_ch_mut, "a CharacterEntity");
    typed_accessors!(Tower, TowerEntity, tower, tower_mut, as_tower, as_tower_mut, "a TowerEntity");
    typed_accessors!(Projectile, ProjectileEntity, proj, proj_mut, as_proj, as_proj_mut, "a ProjectileEntity");
    typed_accessors!(AreaEffect, AreaEffectEntity, aoe, aoe_mut, as_aoe, as_aoe_mut, "an AreaEffectEntity");
    typed_accessors!(ActionOwner, ActionOwnerEntity, aoo, aoo_mut, as_aoo, as_aoo_mut, "an ActionOwnerEntity");

    pub fn base_id(&self, entity: EntityRef) -> i32 {
        self.slots[entity.index()].base().id()
    }
}
