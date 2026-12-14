//! ActionOwner:706-920: the runs an owner class makes for an action (taunt, uppercut, pushbacks,
//! chains, blowdarts, projectiles' runs and swaps, capture). Defaults inline.

use super::{OwnerClass, refuse_named};
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::projectile::projectile_entity as pr;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::{character_entity as ch, tower_entity as tw, world_entity as we};
use crate::pathfinding::grid_entities::EntityRef;

type Made = Option<ActionInstance>;

const NOT_CHARACTER: &str = " on an owner other than a character, not modelled";
const NOT_UNIT: &str = " on an owner that is not a unit, building or tower, not modelled";
const NOT_PROJECTILE: &str = " on an owner other than a projectile, not modelled";
const RUNS_NOT_PROJECTILE: &str = " runs on an owner other than a projectile, which is not modelled";

pub fn taunt(
    w: &mut BattleWorld,
    me: EntityRef,
    action: ActionRef,
    instigator: Option<EntityRef>,
    forced: Option<EntityRef>,
    phase: i32,
) -> Made {
    match OwnerClass::of(w, me) {
        OwnerClass::Character => Some(ch::taunt(w, me, action, instigator, forced, phase)),
        OwnerClass::Tower => Some(tw::taunt(w, me, action, instigator, forced, phase)),
        _ => None,
    }
}

pub fn uppercut(w: &mut BattleWorld, me: EntityRef, action: ActionRef, phase: i32, instigator: Option<EntityRef>) -> Made {
    match OwnerClass::of(w, me) {
        OwnerClass::Character => Some(ch::uppercut(w, me, action, phase, instigator)),
        _ => refuse_named(w, action, NOT_CHARACTER),
    }
}

pub fn pushback_from_instigator(
    w: &mut BattleWorld,
    me: EntityRef,
    action: ActionRef,
    phase: i32,
    instigator: Option<EntityRef>,
    cause_x: i32,
) -> Made {
    match OwnerClass::of(w, me) {
        OwnerClass::Character => Some(ch::pushback_from_instigator(w, me, action, phase, instigator, cause_x)),
        _ => refuse_named(w, action, NOT_CHARACTER),
    }
}

pub fn knockback(w: &mut BattleWorld, me: EntityRef, action: ActionRef, phase: i32, instigator: Option<EntityRef>) -> Made {
    match OwnerClass::of(w, me) {
        OwnerClass::Character => Some(ch::knockback(w, me, action, phase, instigator)),
        _ => refuse_named(w, action, NOT_CHARACTER),
    }
}

pub fn attack_chain(w: &mut BattleWorld, me: EntityRef, action: ActionRef, holder: EntityRef) -> Made {
    match OwnerClass::of(w, me) {
        OwnerClass::Character => Some(ch::attack_chain(w, me, action, holder)),
        _ => refuse_named(w, action, NOT_CHARACTER),
    }
}

pub fn dashing_attack_chain(w: &mut BattleWorld, me: EntityRef, action: ActionRef, holder: EntityRef) -> Made {
    match OwnerClass::of(w, me) {
        OwnerClass::Character => Some(ch::dashing_attack_chain(w, me, action, holder)),
        _ => refuse_named(w, action, NOT_CHARACTER),
    }
}

pub fn goblin_drill_relocate(w: &mut BattleWorld, me: EntityRef, action: ActionRef, holder: EntityRef) -> Made {
    match OwnerClass::of(w, me) {
        OwnerClass::Character => Some(ch::goblin_drill_relocate(w, me, action, holder)),
        _ => refuse_named(w, action, NOT_CHARACTER),
    }
}

pub fn blowdart_dart_select(w: &mut BattleWorld, me: EntityRef, action: ActionRef, instigator: Option<EntityRef>) -> Made {
    match OwnerClass::of(w, me) {
        OwnerClass::Character => Some(ch::blowdart_dart_select(w, me, action, instigator)),
        _ => refuse_named(w, action, NOT_CHARACTER),
    }
}

pub fn blowdart_controller(w: &mut BattleWorld, me: EntityRef, action: ActionRef, instigator: Option<EntityRef>) -> Made {
    match OwnerClass::of(w, me) {
        c if c.world() => Some(we::blowdart_controller(w, me, action, instigator)),
        _ => refuse_named(w, action, NOT_UNIT),
    }
}

pub fn blowdart_damage(w: &mut BattleWorld, me: EntityRef, action: ActionRef, instigator: Option<EntityRef>) -> Made {
    match OwnerClass::of(w, me) {
        c if c.world() => Some(we::blowdart_damage(w, me, action, instigator)),
        _ => refuse_named(w, action, NOT_UNIT),
    }
}

pub fn damaging_push_back(w: &mut BattleWorld, me: EntityRef, action: ActionRef, phase: i32) -> Made {
    match OwnerClass::of(w, me) {
        OwnerClass::Character => Some(ch::damaging_push_back(w, me, action, phase)),
        _ => refuse_named(w, action, NOT_CHARACTER),
    }
}

pub fn executioner_controller(w: &mut BattleWorld, me: EntityRef, action: ActionRef, phase: i32) -> Made {
    match OwnerClass::of(w, me) {
        OwnerClass::Projectile => Some(pr::executioner_controller(w, me, action, phase)),
        _ => refuse_named(w, action, NOT_PROJECTILE),
    }
}

pub fn change_projectile_data(w: &mut BattleWorld, me: EntityRef, row_name: &str) {
    match OwnerClass::of(w, me) {
        OwnerClass::Projectile => pr::change_projectile_data(w, me, row_name),
        _ => crate::refuse!("a projectile row's swap on an owner other than a projectile, not modelled"),
    }
}

pub fn projectile_deflected(w: &mut BattleWorld, me: EntityRef, action: ActionRef, cause: Option<EntityRef>) {
    match OwnerClass::of(w, me) {
        OwnerClass::Projectile => pr::projectile_deflected(w, me, action, cause),
        _ => refuse_named(w, action, RUNS_NOT_PROJECTILE),
    }
}

pub fn mirrored_extra_spell(w: &mut BattleWorld, me: EntityRef, action: ActionRef) {
    match OwnerClass::of(w, me) {
        OwnerClass::Projectile => pr::mirrored_extra_spell(w, me, action),
        _ => refuse_named(w, action, " mirrors a cause other than a projectile, which is not modelled"),
    }
}

pub fn shoot_projectiles_across(w: &mut BattleWorld, me: EntityRef, action: ActionRef) {
    match OwnerClass::of(w, me) {
        OwnerClass::Projectile => pr::shoot_projectiles_across(w, me, action),
        _ => refuse_named(w, action, RUNS_NOT_PROJECTILE),
    }
}

pub fn rolling_projectile(w: &mut BattleWorld, me: EntityRef, action: ActionRef, phase: i32) -> Made {
    match OwnerClass::of(w, me) {
        OwnerClass::Projectile => Some(pr::rolling_projectile(w, me, action, phase)),
        _ => refuse_named(w, action, NOT_PROJECTILE),
    }
}

pub fn capture_character(w: &mut BattleWorld, me: EntityRef, action: ActionRef, phase: i32) -> Made {
    match OwnerClass::of(w, me) {
        OwnerClass::Character => Some(ch::capture_character(w, me, action, phase)),
        OwnerClass::Projectile => Some(pr::capture_character(w, me, action, phase)),
        _ => refuse_named(
            w,
            action,
            " on an owner other than a projectile or a character, not modelled",
        ),
    }
}
