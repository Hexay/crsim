//! What the Royal Chef's cooking reads and does through its king: the towers, the troops it may
//! level, their state and hit points, the throw gate and the throw. Free fns over the host's handle
//! (a king tower), each answered by TowerEntity's anonymous host.

use std::sync::Arc;

use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::projectile::projectile_data::ProjectileData;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::tower_entity as tw;
use crate::pathfinding::grid_entities::EntityRef;

/// The host is always a tower.
fn king(w: &BattleWorld, host: EntityRef) -> EntityRef {
    if w.as_tower(host).is_none() {
        unreachable!("a {} is no cooking host", w.slot(host).class_name());
    }
    host
}

pub fn towers(w: &BattleWorld, host: EntityRef) -> Vec<i32> {
    tw::cooking_towers(w, king(w, host))
}

pub fn attacking(w: &BattleWorld, host: EntityRef, tower_id: i32) -> bool {
    tw::cooking_attacking(w, king(w, host), tower_id)
}

pub fn scaled(w: &BattleWorld, host: EntityRef, tower_id: i32, contribution: i32) -> i32 {
    tw::cooking_scaled(w, king(w, host), tower_id, contribution)
}

pub fn candidates(w: &mut BattleWorld, host: EntityRef, filter: &GameObjectFilter) -> Vec<i32> {
    let host = king(w, host);
    tw::cooking_candidates(w, host, filter)
}

pub fn found(w: &BattleWorld, host: EntityRef, id: i32) -> bool {
    tw::cooking_found(w, king(w, host), id)
}

pub fn state(w: &BattleWorld, host: EntityRef, id: i32) -> i32 {
    tw::cooking_state(w, king(w, host), id)
}

pub fn has_hit_points(w: &BattleWorld, host: EntityRef, id: i32) -> bool {
    tw::cooking_has_hit_points(w, king(w, host), id)
}

pub fn maximum(w: &BattleWorld, host: EntityRef, id: i32) -> i32 {
    tw::cooking_maximum(w, king(w, host), id)
}

pub fn current(w: &BattleWorld, host: EntityRef, id: i32) -> i32 {
    tw::cooking_current(w, king(w, host), id)
}

pub fn scaled_threshold(w: &BattleWorld, host: EntityRef, id: i32, base: i32) -> i32 {
    tw::cooking_scaled_threshold(w, king(w, host), id, base)
}

pub fn buff_count(w: &BattleWorld, host: EntityRef, id: i32, buff: &str) -> i32 {
    tw::cooking_buff_count(w, king(w, host), id, buff)
}

pub fn squared_distance(w: &BattleWorld, host: EntityRef, tower_id: i32, id: i32) -> i32 {
    tw::cooking_squared_distance(w, king(w, host), tower_id, id)
}

pub fn throw_allowed(
    w: &BattleWorld,
    host: EntityRef,
    tower_id: i32,
    wait_after_attack_ms: i32,
    threshold_ms: i32,
) -> bool {
    tw::cooking_throw_allowed(w, king(w, host), tower_id, wait_after_attack_ms, threshold_ms)
}

pub fn turn(w: &mut BattleWorld, host: EntityRef, tower_id: i32, id: i32) {
    let host = king(w, host);
    tw::cooking_turn(w, host, tower_id, id)
}

pub fn throw_at(
    w: &mut BattleWorld,
    host: EntityRef,
    projectile: &Arc<ProjectileData>,
    tower_id: i32,
    target_id: i32,
    start_offset: i32,
) {
    let host = king(w, host);
    tw::cooking_throw_at(w, host, projectile, tower_id, target_id, start_offset)
}
