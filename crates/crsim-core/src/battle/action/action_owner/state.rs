//! ActionOwner:23-145: hit points, variables, point, level, data, attack sequence, berserk and
//! the instigator check.

use super::{NO_UNIT_ROW, OwnerClass};
use crate::battle::action::berserk::Event;
use crate::battle::filter::object_census::ObjectCensus;
use crate::battle::projectile::projectile_entity as pr;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::{action_owner_entity as ao, area_effect_entity as ae};
use crate::battle::unit::{character_entity as ch, world_entity as we};
use crate::pathfinding::combat::hit_points::HitPoints;
use crate::pathfinding::grid_entities::EntityRef;

pub fn action_hit_points(w: &BattleWorld, me: EntityRef) -> Option<&HitPoints> {
    match OwnerClass::of(w, me) {
        OwnerClass::Tower | OwnerClass::Character => w.we(me).hit_points.as_ref(),
        OwnerClass::AreaEffect => w.aoe(me).action_hit_points(),
        OwnerClass::ActionOwner => w.aoo(me).action_hit_points(),
        OwnerClass::Projectile => w.proj(me).action_hit_points(),
    }
}

/// `actionHitPoints()` to write through: only a world entity answers with hit points.
pub fn action_hit_points_mut(w: &mut BattleWorld, me: EntityRef) -> Option<&mut HitPoints> {
    match OwnerClass::of(w, me) {
        OwnerClass::Tower | OwnerClass::Character => w.we_mut(me).hit_points.as_mut(),
        OwnerClass::AreaEffect | OwnerClass::ActionOwner | OwnerClass::Projectile => None,
    }
}

pub fn variable(w: &BattleWorld, me: EntityRef, key: i32) -> i32 {
    match OwnerClass::of(w, me) {
        OwnerClass::Tower | OwnerClass::Character => we::variable(w, me, key),
        OwnerClass::AreaEffect => ae::variable(w, me, key),
        OwnerClass::ActionOwner => ao::variable(w, me, key),
        OwnerClass::Projectile => pr::variable(w, me, key),
    }
}

pub fn set_variable(w: &mut BattleWorld, me: EntityRef, key: i32, value: i32) {
    match OwnerClass::of(w, me) {
        OwnerClass::Tower | OwnerClass::Character => w.we_mut(me).set_variable(key, value),
        OwnerClass::AreaEffect => w.aoe_mut(me).set_variable(key, value),
        OwnerClass::ActionOwner => w.aoo_mut(me).set_variable(key, value),
        OwnerClass::Projectile => w.proj_mut(me).set_variable(key, value),
    }
}

pub fn action_x(w: &BattleWorld, me: EntityRef) -> i32 {
    match OwnerClass::of(w, me) {
        OwnerClass::Tower | OwnerClass::Character => w.we(me).action_x(),
        OwnerClass::AreaEffect => w.aoe(me).action_x(),
        OwnerClass::ActionOwner => w.aoo(me).action_x(),
        OwnerClass::Projectile => w.proj(me).action_x(),
    }
}

pub fn action_x_base(w: &BattleWorld, me: EntityRef) -> i32 {
    0
}

pub fn action_alive(w: &BattleWorld, me: EntityRef) -> bool {
    HitPoints::alive_of(action_hit_points(w, me))
}

pub fn action_packed_level(w: &BattleWorld, me: EntityRef) -> i32 {
    match OwnerClass::of(w, me) {
        OwnerClass::Tower | OwnerClass::Character => w.we(me).packed_level,
        OwnerClass::AreaEffect => w.aoe(me).action_packed_level(),
        OwnerClass::Projectile => w.proj(me).action_packed_level(),
        OwnerClass::ActionOwner => action_packed_level_base(w, me),
    }
}

pub fn action_packed_level_base(w: &BattleWorld, me: EntityRef) -> i32 {
    crate::refuse!("this owner has no level")
}

pub fn change_level(w: &mut BattleWorld, me: EntityRef, packed: i32) {
    match OwnerClass::of(w, me) {
        OwnerClass::Character => ch::change_level(w, me, packed),
        OwnerClass::Tower => we::change_level(w, me, packed),
        _ => change_level_base(w, me, packed),
    }
}

pub fn change_level_base(w: &mut BattleWorld, me: EntityRef, packed: i32) {
    crate::refuse!("this owner's level cannot change")
}

pub fn census(w: &BattleWorld, me: EntityRef) -> ObjectCensus<'_> {
    match OwnerClass::of(w, me) {
        c if c.world() => we::census(w, me),
        _ => census_base(w, me),
    }
}

pub fn census_base(w: &BattleWorld, me: EntityRef) -> ObjectCensus<'_> {
    crate::refuse!("this owner cannot count the battle's objects")
}

pub fn change_data(w: &mut BattleWorld, me: EntityRef, row_name: &str, reset_target: bool) {
    match OwnerClass::of(w, me) {
        OwnerClass::Character => ch::change_data(w, me, row_name, reset_target),
        OwnerClass::Tower => we::change_data(w, me, row_name, reset_target),
        _ => change_data_base(w, me, row_name, reset_target),
    }
}

pub fn change_data_base(w: &mut BattleWorld, me: EntityRef, row_name: &str, reset_target: bool) {
    crate::refuse!("this owner's data cannot change")
}

pub fn set_attack_sequence_index(w: &mut BattleWorld, me: EntityRef, index: i32, even_if_combat_disabled: bool) {
    match OwnerClass::of(w, me) {
        c if c.world() => we::set_attack_sequence_index(w, me, index, even_if_combat_disabled),
        _ => set_attack_sequence_index_base(w, me, index, even_if_combat_disabled),
    }
}

pub fn set_attack_sequence_index_base(w: &mut BattleWorld, me: EntityRef, index: i32, even_if_combat_disabled: bool) {
    crate::refuse!("this owner has no attack sequence")
}

pub fn reset_hit_in_progress(w: &mut BattleWorld, me: EntityRef, even_if_combat_disabled: bool) {
    match OwnerClass::of(w, me) {
        c if c.world() => we::reset_hit_in_progress(w, me, even_if_combat_disabled),
        _ => reset_hit_in_progress_base(w, me, even_if_combat_disabled),
    }
}

pub fn reset_hit_in_progress_base(w: &mut BattleWorld, me: EntityRef, even_if_combat_disabled: bool) {
    crate::refuse!("this owner has no attack sequence")
}

pub fn set_instant_hit(w: &mut BattleWorld, me: EntityRef) {
    match OwnerClass::of(w, me) {
        c if c.world() => w.we_mut(me).set_instant_hit(),
        _ => set_instant_hit_base(w, me),
    }
}

pub fn set_instant_hit_base(w: &mut BattleWorld, me: EntityRef) {
    crate::refuse!("this owner has no targeting to hit instantly with")
}

pub fn attack_sequence_index(w: &BattleWorld, me: EntityRef) -> i32 {
    match OwnerClass::of(w, me) {
        c if c.world() => w.we(me).attack_sequence_index(),
        _ => attack_sequence_index_base(w, me),
    }
}

pub fn attack_sequence_index_base(w: &BattleWorld, me: EntityRef) -> i32 {
    crate::refuse!("this owner has no attack sequence")
}

pub fn berserked(w: &mut BattleWorld, me: EntityRef, event: Event, before: i32, index: i32) {
    match OwnerClass::of(w, me) {
        c if c.world() => we::berserked(w, me, event, before, index),
        _ => berserked_base(w, me, event, before, index),
    }
}

pub fn berserked_base(w: &mut BattleWorld, me: EntityRef, event: Event, before: i32, index: i32) {}

pub fn action_unit_global_id(w: &BattleWorld, me: EntityRef) -> i32 {
    match OwnerClass::of(w, me) {
        c if c.world() => w.we(me).action_unit_global_id(),
        _ => action_unit_global_id_base(w, me),
    }
}

pub fn action_unit_global_id_base(w: &BattleWorld, me: EntityRef) -> i32 {
    NO_UNIT_ROW
}

pub fn instigator_checked(
    w: &mut BattleWorld,
    me: EntityRef,
    action: &str,
    instigator: Option<EntityRef>,
    scheduled: Option<&str>,
) {
    match OwnerClass::of(w, me) {
        c if c.world() => we::instigator_checked(w, me, action, instigator, scheduled),
        _ => instigator_checked_base(w, me, action, instigator, scheduled),
    }
}

pub fn instigator_checked_base(
    w: &mut BattleWorld,
    me: EntityRef,
    action: &str,
    instigator: Option<EntityRef>,
    scheduled: Option<&str>,
) {
}
