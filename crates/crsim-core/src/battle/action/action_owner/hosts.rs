//! ActionOwner:147-232: friend collecting, cooking, snipe, projectile speed, shape selector,
//! path and target resets and the delivered ability. A host is the owner itself (`EntityRef`);
//! its calls are the host module's free fns.

use super::{OwnerClass, name_of};
use crate::battle::action::action_ref::ActionRef;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_entity as ch;
use crate::battle::unit::{tower_entity as tw, world_entity as we};
use crate::pathfinding::grid_entities::EntityRef;

pub fn friend_collecting(w: &mut BattleWorld, me: EntityRef) -> EntityRef {
    match OwnerClass::of(w, me) {
        OwnerClass::Character => me,
        _ => friend_collecting_base(w, me),
    }
}

pub fn friend_collecting_base(w: &mut BattleWorld, me: EntityRef) -> EntityRef {
    crate::refuse!("this owner cannot collect friends")
}

pub fn cooking_host(w: &mut BattleWorld, me: EntityRef) -> EntityRef {
    match OwnerClass::of(w, me) {
        OwnerClass::Tower => tw::cooking_host(w, me),
        _ => cooking_host_base(w, me),
    }
}

pub fn cooking_host_base(w: &mut BattleWorld, me: EntityRef) -> EntityRef {
    crate::refuse!("a Royal Chef's cooking on an owner other than a king tower is not modelled")
}

pub fn snipe_host(w: &mut BattleWorld, me: EntityRef, action: ActionRef) -> EntityRef {
    match OwnerClass::of(w, me) {
        OwnerClass::Character => me,
        _ => snipe_host_base(w, me, action),
    }
}

pub fn snipe_host_base(w: &mut BattleWorld, me: EntityRef, action: ActionRef) -> EntityRef {
    crate::refuse!("a snipe on an owner other than a character is not modelled")
}

pub fn override_projectile_speed(w: &mut BattleWorld, me: EntityRef, action: &str, speed: i32) {
    match OwnerClass::of(w, me) {
        OwnerClass::Projectile => w.proj_mut(me).override_projectile_speed(action, speed),
        _ => override_projectile_speed_base(w, me, action, speed),
    }
}

pub fn override_projectile_speed_base(w: &mut BattleWorld, me: EntityRef, action: &str, speed: i32) {
    crate::refuse!(
        "{action} overrides the speed of an owner other than a projectile, which is not modelled"
    )
}

pub fn shape_selector_host(w: &mut BattleWorld, me: EntityRef) -> EntityRef {
    match OwnerClass::of(w, me) {
        OwnerClass::Character | OwnerClass::AreaEffect => me,
        _ => shape_selector_host_base(w, me),
    }
}

pub fn shape_selector_host_base(w: &mut BattleWorld, me: EntityRef) -> EntityRef {
    crate::refuse!(
        "a shape selector on an owner other than an area effect or a character is not modelled"
    )
}

pub fn reset_path(w: &mut BattleWorld, me: EntityRef, action: ActionRef) {
    match OwnerClass::of(w, me) {
        c if c.world() => we::reset_path(w, me, action),
        _ => reset_path_base(w, me, action),
    }
}

pub fn reset_path_base(w: &mut BattleWorld, me: EntityRef, action: ActionRef) {
    crate::refuse!(
        "{} resets the path of an owner that is neither a character nor a building",
        name_of(w, action)
    )
}

pub fn ability_delivered(w: &mut BattleWorld, me: EntityRef) {
    match OwnerClass::of(w, me) {
        OwnerClass::Character => ch::ability_delivered(w, me),
        _ => ability_delivered_base(w, me),
    }
}

pub fn ability_delivered_base(w: &mut BattleWorld, me: EntityRef) {}

pub fn reset_target(w: &mut BattleWorld, me: EntityRef, action: ActionRef) {
    match OwnerClass::of(w, me) {
        c if c.world() => we::reset_target(w, me, action),
        _ => reset_target_base(w, me, action),
    }
}

pub fn reset_target_base(w: &mut BattleWorld, me: EntityRef, action: ActionRef) {
    crate::refuse!(
        "{} resets the target of an owner that is neither a character nor a building",
        name_of(w, action)
    )
}
