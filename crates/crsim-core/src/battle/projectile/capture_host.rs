//! What a capture run asks of what carries it. Two hosts answer it, ProjectileEntity's and CharacterEntity's (the evolved Goblin Cage), so a host is its
//! entity's `EntityRef` and each method a fn matching its slot (`projectile_entity::capture_host_*`,
//! `character_entity::capture_*`). `world()` is `w`.

use super::projectile_entity;
use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::battle::unit::character_entity;
use crate::pathfinding::grid_entities::EntityRef;

/// Which of the two hosts `host` is: true for a projectile, false for a character.
fn projectile(w: &BattleWorld, host: EntityRef) -> bool {
    match w.slot(host) {
        Slot::Projectile(_) => true,
        Slot::Character(_) => false,
        slot => panic!("a {} is no CaptureHost", slot.class_name()),
    }
}

pub fn owner(w: &BattleWorld, host: EntityRef) -> EntityRef {
    if projectile(w, host) {
        projectile_entity::capture_host_owner(w, host)
    } else {
        character_entity::capture_owner(w, host)
    }
}

pub fn id(w: &BattleWorld, host: EntityRef) -> i32 {
    if projectile(w, host) {
        projectile_entity::capture_host_id(w, host)
    } else {
        character_entity::capture_id(w, host)
    }
}

pub fn name(w: &BattleWorld, host: EntityRef) -> String {
    if projectile(w, host) {
        projectile_entity::capture_host_name(w, host)
    } else {
        character_entity::capture_name(w, host)
    }
}

pub fn x(w: &BattleWorld, host: EntityRef) -> i32 {
    if projectile(w, host) {
        projectile_entity::capture_host_x(w, host)
    } else {
        character_entity::capture_x(w, host)
    }
}

pub fn y(w: &BattleWorld, host: EntityRef) -> i32 {
    if projectile(w, host) {
        projectile_entity::capture_host_y(w, host)
    } else {
        character_entity::capture_y(w, host)
    }
}

pub fn action_holder(w: &mut BattleWorld, host: EntityRef) -> EntityRef {
    if projectile(w, host) {
        projectile_entity::capture_host_action_holder(w, host)
    } else {
        character_entity::capture_action_holder(w, host)
    }
}

pub fn claims(w: &BattleWorld, host: EntityRef) -> bool {
    if projectile(w, host) {
        projectile_entity::capture_host_claims(w, host)
    } else {
        character_entity::capture_claims(w, host)
    }
}

pub fn query(
    w: &mut BattleWorld,
    host: EntityRef,
    radius: i32,
    filter: &GameObjectFilter,
) -> Vec<EntityRef> {
    if projectile(w, host) {
        projectile_entity::capture_host_query(w, host, radius, filter)
    } else {
        character_entity::capture_query(w, host, radius, filter)
    }
}

pub fn passes(
    w: &mut BattleWorld,
    host: EntityRef,
    unit: EntityRef,
    filter: &GameObjectFilter,
) -> bool {
    if projectile(w, host) {
        projectile_entity::capture_host_passes(w, host, unit, filter)
    } else {
        character_entity::capture_passes(w, host, unit, filter)
    }
}

pub fn buff(w: &mut BattleWorld, host: EntityRef, unit: EntityRef, buff: &str, time_ms: i32) {
    if projectile(w, host) {
        projectile_entity::capture_host_buff(w, host, unit, buff, time_ms)
    } else {
        character_entity::capture_buff(w, host, unit, buff, time_ms)
    }
}

pub fn schedule_on_owner(w: &mut BattleWorld, host: EntityRef, cause: EntityRef, action: &str) {
    if projectile(w, host) {
        projectile_entity::capture_host_schedule_on_owner(w, host, cause, action)
    } else {
        character_entity::capture_schedule_on_owner(w, host, cause, action)
    }
}

pub fn has_capture(w: &mut BattleWorld, host: EntityRef) {
    if projectile(w, host) {
        projectile_entity::capture_host_has_capture(w, host)
    } else {
        character_entity::capture_has_capture(w, host)
    }
}

pub fn hit_step(w: &BattleWorld, host: EntityRef, step_ms: i32) -> i32 {
    if projectile(w, host) {
        projectile_entity::capture_host_hit_step(w, host, step_ms)
    } else {
        character_entity::capture_hit_step(w, host, step_ms)
    }
}

pub fn hit(w: &mut BattleWorld, host: EntityRef, unit: EntityRef, damage_per_hit: i32) {
    if projectile(w, host) {
        projectile_entity::capture_host_hit(w, host, unit, damage_per_hit)
    } else {
        character_entity::capture_hit(w, host, unit, damage_per_hit)
    }
}
