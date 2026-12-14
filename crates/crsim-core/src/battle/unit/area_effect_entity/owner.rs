//! An area effect's binding and its side of ActionOwner and SpawnHost.
//! Split: hosts.rs holds the host objects it hands its actions.

use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_owner::name_of;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_run::Run;
use crate::battle::action::damage_type::DamageType;
use crate::battle::spawn::spawn_arguments::SpawnArguments;
use crate::battle::unit::area_effect_binding::AreaEffectBinding;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_spawns;
use crate::battle::unit::goblinstein_run::GoblinsteinRun;
use crate::battle::unit::world_entity::{self, thrown};
use crate::battle::action::action_context::ContextRef;
use crate::pathfinding::combat::hit_points::HitPoints;
use crate::pathfinding::grid_entities::EntityRef;

use super::AreaEffectEntity;

pub fn binding(w: &BattleWorld, me: EntityRef) -> AreaEffectBinding<'_> {
    AreaEffectBinding { w, area: me }
}

/// The action row `name` built over this area's binding, adopted into the world.
pub(crate) fn build_action(w: &mut BattleWorld, me: EntityRef, name: &str) -> ActionRef {
    let rows = w.actions.clone().expect("a world with action rows");
    let built = thrown(rows.build(name, &binding(w, me)));
    w.adopt(built)
}

pub fn run_from_instigated(
    w: &mut BattleWorld,
    me: EntityRef,
    _action: ActionRef,
    action_to_execute: &str,
    instigated: EntityRef,
) {
    let built = build_action(w, me, action_to_execute);
    action_holder::schedule_caused(w, me, built, OWN_DELAY, false, Some(instigated));
}

pub fn spawn_characters(w: &mut BattleWorld, me: EntityRef, arguments: &SpawnArguments) -> Vec<EntityRef> {
    character_spawns::spawn_characters(w, me, arguments)
}

pub fn hand_over_champion(w: &mut BattleWorld, me: EntityRef, child: EntityRef) {
    w.hand_over_champion(me, child);
}

#[allow(clippy::too_many_arguments)]
pub fn spawn_area_effect(
    w: &mut BattleWorld,
    me: EntityRef,
    action: &str,
    area_effect: &str,
    source: EntityRef,
    offset_x: i32,
    offset_y: i32,
    phase: i32,
    enemy: bool,
) {
    w.spawn_area_effect(me, action, area_effect, source, offset_x, offset_y, phase, enemy);
}

/// 17.456 (libg ActionSpawn_execute 0x11c1b74, area effect type): at this area effect's x/y plus the
/// offsets, the side and level from the source; the action on it is scheduled as a character's is.
#[allow(clippy::too_many_arguments)]
pub fn spawn_area_effect_at(
    w: &mut BattleWorld,
    me: EntityRef,
    action: &str,
    area_effect: &str,
    source: EntityRef,
    offset_x: i32,
    offset_y: i32,
    on_spawned: Option<&str>,
    context: Option<ContextRef>,
    phase: i32,
    enemy: bool,
) {
    let spawned = w.spawn_area_effect(me, action, area_effect, source, offset_x, offset_y, phase, enemy);
    if let Some(on_spawned) = on_spawned {
        let cause = world_entity::on_spawned_cause(w, source);
        super::run_on_spawned_caused(w, spawned, on_spawned, cause, context);
    }
}

pub fn goblinstein_ability(w: &mut BattleWorld, me: EntityRef, action: ActionRef, phase: i32) -> ActionInstance {
    if !w.aoe(me).data.follows_parent {
        crate::refuse!(
            "{} on {}, which follows nothing, is not modelled",
            name_of(w, action),
            w.aoe(me).name.as_deref().unwrap_or("null")
        );
    }
    let (tick, id, name) = (w.tick(), w.base_id(me), name_of(w, action));
    w.events.goblinstein_started(tick, id, &name, phase);
    let run = Run::GoblinsteinRun(Box::new(GoblinsteinRun::new(action, me)));
    ActionInstance::new(w, action, run)
}

pub fn cannon_bomb(w: &mut BattleWorld, me: EntityRef, action: ActionRef, phase: i32) {
    w.cannon_bomb(me, action, phase);
}

/// The parent when it is an
/// ActionOwner; every slot is one, so the parent as it stands.
pub fn area_effect_parent(w: &BattleWorld, me: EntityRef) -> Option<EntityRef> {
    w.aoe(me).parent
}

pub fn variable(w: &BattleWorld, me: EntityRef, key: i32) -> i32 {
    w.aoe(me).variables.get(&key).copied().unwrap_or_else(|| w.variable_start(key))
}

pub fn kill_by(_w: &mut BattleWorld, _me: EntityRef, _killer: Option<EntityRef>) {
    crate::refuse!("killing an area effect is not modelled");
}

pub fn queue_typed_hit(_w: &mut BattleWorld, _me: EntityRef, _source: Option<EntityRef>, _amount: i32, _kind: &DamageType) {
    crate::refuse!("a typed hit on an area effect is not modelled");
}

impl AreaEffectEntity {
    pub fn set_cast_id(&mut self, cast_id: i32) {
        self.cast_id = cast_id;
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

    pub fn action_area_effect(&self) -> bool {
        true
    }

    pub fn action_hit_points(&self) -> Option<&HitPoints> {
        None
    }

    pub fn action_packed_level(&self) -> i32 {
        self.packed_level
    }

    pub fn set_variable(&mut self, key: i32, value: i32) {
        self.variables.insert(key, value);
    }
}
