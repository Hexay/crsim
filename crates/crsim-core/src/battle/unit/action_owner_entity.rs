//! An action owner with no body of its own: a position, side and level its actions read, its
//! holder and variables. Stands in for an area effect or event building without their update.

use std::collections::BTreeMap;

use crate::battle::action::action_holder::ActionHolder;
use crate::battle::action::damage_type::DamageType;
use crate::battle::battle_entity::{BattleEntity, KIND_AREA_EFFECT};
use crate::battle::spawn::spawn_arguments::SpawnArguments;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_spawns;
use crate::battle::unit::rand_only_binding::RandOnlyBinding;
use crate::pathfinding::combat::hit_points::HitPoints;
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug)]
pub struct ActionOwnerEntity {
    pub base: BattleEntity,
    pub name: String,
    pub side: i32,
    pub x: i32,
    pub y: i32,
    pub packed_level: i32,
    pub action_holder: ActionHolder,
    /// Lookup only; iteration order is never observed.
    pub variables: BTreeMap<i32, i32>,
}

impl ActionOwnerEntity {
    /// `me` is the handle the slot will take.
    pub fn new(_w: &BattleWorld, me: EntityRef, name: String, side: i32, x: i32, y: i32, packed_level: i32) -> Self {
        let action_holder = ActionHolder::new(Some(me), true);
        ActionOwnerEntity {
            base: BattleEntity::new(KIND_AREA_EFFECT),
            name,
            side,
            x,
            y,
            packed_level,
            action_holder,
            variables: BTreeMap::new(),
        }
    }

    pub fn action_x(&self) -> i32 {
        self.x
    }

    pub fn kind(&self) -> i32 {
        self.base.kind()
    }

    pub fn is_character(&self) -> bool {
        false
    }

    pub fn prestige(&self) -> i32 {
        0
    }

    pub fn action_hit_points(&self) -> Option<&HitPoints> {
        None
    }

    pub fn set_variable(&mut self, key: i32, value: i32) {
        self.variables.insert(key, value);
    }

    pub fn is_removable(&self) -> bool {
        false
    }
}

pub fn spawn_characters(w: &mut BattleWorld, me: EntityRef, arguments: &SpawnArguments) -> Vec<EntityRef> {
    character_spawns::spawn_characters(w, me, arguments)
}

pub fn hand_over_champion(w: &mut BattleWorld, me: EntityRef, child: EntityRef) {
    w.hand_over_champion(me, child);
}

pub fn binding(w: &BattleWorld, me: EntityRef) -> RandOnlyBinding<'_> {
    RandOnlyBinding { world: w, name: w.aoo(me).name.clone(), owner: me }
}

pub fn variable(w: &BattleWorld, me: EntityRef, key: i32) -> i32 {
    let owner = w.aoo(me);
    owner.variables.get(&key).copied().unwrap_or_else(|| w.variable_start(key))
}

pub fn kill_by(w: &mut BattleWorld, me: EntityRef, _killer: Option<EntityRef>) {
    crate::refuse!("{} stands in for an object that is never killed", w.aoo(me).name);
}

pub fn queue_typed_hit(
    w: &mut BattleWorld,
    me: EntityRef,
    _source: Option<EntityRef>,
    _amount: i32,
    _kind: &DamageType,
) {
    crate::refuse!("{} stands in for an object that takes no hits", w.aoo(me).name);
}
