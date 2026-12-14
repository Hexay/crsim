//! What a friend collection needs from the character it runs on (`ActionOwner.friendCollecting`):
//! free fns over the host's handle, answered by CharacterEntity's anonymous host.

use std::sync::Arc;

use crate::battle::action::action_ref::ActionRef;
use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::projectile::projectile_data::ProjectileData;
use crate::battle::target_locks::TargetLocks;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_entity as ch;
use crate::pathfinding::grid_entities::EntityRef;

/// The host is always a character.
fn unit(w: &BattleWorld, host: EntityRef) -> EntityRef {
    if w.as_ch(host).is_none() {
        unreachable!("a {} is no friend-collecting host", w.slot(host).class_name());
    }
    host
}

pub fn owner_id(w: &BattleWorld, host: EntityRef) -> i32 {
    ch::friend_owner_id(w, unit(w, host))
}

pub fn query(w: &mut BattleWorld, host: EntityRef, radius: i32, filter: &GameObjectFilter) -> Vec<i32> {
    let host = unit(w, host);
    ch::friend_query(w, host, radius, filter)
}

pub fn found(w: &BattleWorld, host: EntityRef, id: i32) -> bool {
    ch::friend_found(w, unit(w, host), id)
}

pub fn squared_distance(w: &BattleWorld, host: EntityRef, id: i32) -> i32 {
    ch::friend_squared_distance(w, unit(w, host), id)
}

pub fn no_attack(w: &BattleWorld, host: EntityRef) -> bool {
    ch::friend_no_attack(w, unit(w, host))
}

pub fn hit_speed(w: &mut BattleWorld, host: EntityRef, step_ms: i32) -> i32 {
    ch::friend_hit_speed(w, unit(w, host), step_ms)
}

pub fn locks(w: &mut BattleWorld, host: EntityRef) -> &mut TargetLocks {
    let host = unit(w, host);
    ch::friend_locks(w, host)
}

pub fn request_ability(w: &mut BattleWorld, host: EntityRef) {
    let host = unit(w, host);
    ch::friend_request_ability(w, host)
}

pub fn schedule(w: &mut BattleWorld, host: EntityRef, target_id: i32, action: ActionRef) {
    let host = unit(w, host);
    ch::friend_schedule(w, host, target_id, action)
}

pub fn launch(w: &mut BattleWorld, host: EntityRef, projectile: &Arc<ProjectileData>, friend_id: i32) {
    let host = unit(w, host);
    ch::friend_launch(w, host, projectile, friend_id)
}
