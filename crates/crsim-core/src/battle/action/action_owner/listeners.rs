//! ActionOwner:924-1066: the cause's death, destroyed troops, the clock, barrages and bombs, the
//! alive timer, the filter subject and team, and the kill and hit entries. Defaults inline.

use super::{OwnerClass, refuse_named};
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::{ActionRef, TreeId};
use crate::battle::action::damage_type::DamageType;
use crate::battle::action::functions::IntSupplier;
use crate::battle::action::take_damage::Damage;
use crate::battle::projectile::projectile_entity as pr;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::{action_owner_entity as ao, area_effect_entity as ae};
use crate::battle::unit::{character_entity as ch, world_entity as we};
use crate::pathfinding::grid_entities::EntityRef;

const NOT_CHARACTER: &str = " on an owner other than a character, not modelled";

pub fn instigator_gone(w: &mut BattleWorld, me: EntityRef, action: ActionRef, scheduled: Option<ActionRef>) {
    if OwnerClass::of(w, me).world() {
        we::instigator_gone(w, me, action, scheduled);
    }
}

pub fn troop_destroyed_host(w: &mut BattleWorld, me: EntityRef, action: ActionRef) -> EntityRef {
    match OwnerClass::of(w, me) {
        c if c.world() => we::troop_destroyed_host(w, me, action),
        _ => refuse_named(w, action, " listens for destroyed objects on an object that is not modelled for it"),
    }
}

pub fn action_clock(w: &mut BattleWorld, me: EntityRef, action: ActionRef) -> IntSupplier {
    match OwnerClass::of(w, me) {
        c if c.world() => we::action_clock(w, me, action),
        _ => refuse_named(w, action, " reads the battle clock on an object that is not modelled for it"),
    }
}

pub fn cannon_barrage(w: &mut BattleWorld, me: EntityRef, action: ActionRef, phase: i32) -> Option<ActionInstance> {
    match OwnerClass::of(w, me) {
        OwnerClass::Character => Some(ch::cannon_barrage(w, me, action, phase)),
        _ => refuse_named(w, action, NOT_CHARACTER),
    }
}

pub fn cannon_bomb(w: &mut BattleWorld, me: EntityRef, action: ActionRef, phase: i32) {
    match OwnerClass::of(w, me) {
        OwnerClass::AreaEffect => ae::cannon_bomb(w, me, action, phase),
        _ => refuse_named(w, action, " drops a bomb onto an object other than an area effect, not modelled"),
    }
}

pub fn drop_container(w: &mut BattleWorld, me: EntityRef, action: ActionRef, area_effect: &str, offset_x: i32, offset_y: i32) {
    match OwnerClass::of(w, me) {
        OwnerClass::Character => ch::drop_container(w, me, action, area_effect, offset_x, offset_y),
        _ => refuse_named(w, action, " drops a container from an owner other than a character, not modelled"),
    }
}

pub fn resetable_area_effect(
    w: &mut BattleWorld,
    me: EntityRef,
    action: ActionRef,
    phase: i32,
    instigator: Option<EntityRef>,
) -> Option<ActionInstance> {
    match OwnerClass::of(w, me) {
        OwnerClass::Character => Some(ch::resetable_area_effect(w, me, action, phase, instigator)),
        _ => refuse_named(w, action, NOT_CHARACTER),
    }
}

pub fn alive_timer_fired(w: &mut BattleWorld, me: EntityRef, action: &str) {
    if OwnerClass::of(w, me) == OwnerClass::AreaEffect {
        ae::alive_timer_fired(w, me, action);
    }
}

pub fn alive_age(w: &BattleWorld, me: EntityRef) -> EntityRef {
    match OwnerClass::of(w, me) {
        OwnerClass::AreaEffect => me,
        _ => crate::refuse!("an action run at an age of an owner other than an area effect is not modelled"),
    }
}

pub fn action_character(w: &BattleWorld, me: EntityRef) -> bool {
    match OwnerClass::of(w, me) {
        c if c.world() => w.we(me).action_character(),
        _ => false,
    }
}

pub fn action_filter_subject(w: &BattleWorld, me: EntityRef) -> EntityRef {
    match OwnerClass::of(w, me) {
        c if c.world() => we::action_filter_subject(w, me),
        _ => crate::refuse!("a filter's test of an owner that is not a world entity is not modelled"),
    }
}

pub fn action_team(w: &BattleWorld, me: EntityRef) -> i32 {
    match OwnerClass::of(w, me) {
        c if c.world() => we::action_team(w, me),
        OwnerClass::AreaEffect => ae::action_team(w, me),
        _ => crate::refuse!("this owner has no team"),
    }
}

pub fn filtered_by_team(
    w: &mut BattleWorld,
    me: EntityRef,
    action: &str,
    instigator: Option<EntityRef>,
    same_team: bool,
    chosen: Option<&str>,
) {
    if OwnerClass::of(w, me).world() {
        we::filtered_by_team(w, me, action, instigator, same_team, chosen);
    }
}

pub fn kill_by(w: &mut BattleWorld, me: EntityRef, killer: Option<EntityRef>) {
    match OwnerClass::of(w, me) {
        OwnerClass::Tower | OwnerClass::Character => we::kill_by(w, me, killer),
        OwnerClass::AreaEffect => ae::kill_by(w, me, killer),
        OwnerClass::ActionOwner => ao::kill_by(w, me, killer),
        OwnerClass::Projectile => pr::kill_by(w, me, killer),
    }
}

/// `tree`: the adopted tree `kind`'s actions are in; only a WorldEntity queues the hit.
pub fn queue_typed_hit(
    w: &mut BattleWorld,
    me: EntityRef,
    source: Option<EntityRef>,
    amount: i32,
    kind: &DamageType,
    tree: Option<TreeId>,
) {
    match OwnerClass::of(w, me) {
        OwnerClass::Tower | OwnerClass::Character => we::queue_typed_hit(w, me, source, amount, kind, tree),
        OwnerClass::AreaEffect => ae::queue_typed_hit(w, me, source, amount, kind),
        OwnerClass::ActionOwner => ao::queue_typed_hit(w, me, source, amount, kind),
        OwnerClass::Projectile => pr::queue_typed_hit(w, me, source, amount, kind),
    }
}

pub fn queue_action_damage(w: &mut BattleWorld, me: EntityRef, source: Option<EntityRef>, damage: &Damage, added: i32) {
    match OwnerClass::of(w, me) {
        c if c.world() => we::queue_action_damage(w, me, source, damage, added),
        _ => crate::refuse!("a damage-taking action on an owner other than a character is not modelled"),
    }
}
