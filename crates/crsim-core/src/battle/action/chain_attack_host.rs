//! What a chain projectile attack reads and does through its character: its point and radius,
//! its attack state, the objects it may chain to, the projectiles it launches and the attack's end.
//! Free fns over the host's handle; CharacterEntity is the one implementor (`ch::chain_attack_*`).

use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_entity as ch;
use crate::pathfinding::grid_entities::EntityRef;

pub fn owner_x(w: &BattleWorld, host: EntityRef) -> i32 {
    ch::chain_attack_owner_x(w, host)
}

pub fn owner_y(w: &BattleWorld, host: EntityRef) -> i32 {
    ch::chain_attack_owner_y(w, host)
}

pub fn owner_z(w: &BattleWorld, host: EntityRef) -> i32 {
    ch::chain_attack_owner_z(w, host)
}

pub fn owner_radius(w: &BattleWorld, host: EntityRef) -> i32 {
    ch::chain_attack_owner_radius(w, host)
}

pub fn attacking_or_no_attack(w: &BattleWorld, host: EntityRef) -> bool {
    ch::chain_attack_attacking_or_no_attack(w, host)
}

pub fn targeting_on(w: &BattleWorld, host: EntityRef) -> bool {
    ch::chain_attack_targeting_on(w, host)
}

pub fn time_step(w: &BattleWorld, host: EntityRef, step_ms: i32) -> i32 {
    ch::chain_attack_time_step(w, host, step_ms)
}

pub fn live(w: &BattleWorld, host: EntityRef, id: i32) -> bool {
    ch::chain_attack_live(w, host, id)
}

pub fn x(w: &BattleWorld, host: EntityRef, id: i32) -> i32 {
    ch::chain_attack_x(w, host, id)
}

pub fn y(w: &BattleWorld, host: EntityRef, id: i32) -> i32 {
    ch::chain_attack_y(w, host, id)
}

pub fn z(w: &BattleWorld, host: EntityRef, id: i32) -> i32 {
    ch::chain_attack_z(w, host, id)
}

/// `{x, y, z}`
pub fn projectile_aim(w: &BattleWorld, host: EntityRef, id: i32) -> [i32; 3] {
    ch::chain_attack_projectile_aim(w, host, id)
}

pub fn centre_query(
    w: &mut BattleWorld,
    host: EntityRef,
    x: i32,
    y: i32,
    radius: i32,
    filter: &GameObjectFilter,
) -> Vec<i32> {
    ch::chain_attack_centre_query(w, host, x, y, radius, filter)
}

pub fn priority(w: &BattleWorld, host: EntityRef, id: i32) -> i32 {
    ch::chain_attack_priority(w, host, id)
}

pub fn launch_from_owner(w: &mut BattleWorld, host: EntityRef, projectile: &str, target_id: i32) -> i32 {
    ch::chain_attack_launch_from_owner(w, host, projectile, target_id)
}

#[allow(clippy::too_many_arguments)]
pub fn launch_from(
    w: &mut BattleWorld,
    host: EntityRef,
    projectile: &str,
    target_id: i32,
    x: i32,
    y: i32,
    z: i32,
) -> i32 {
    ch::chain_attack_launch_from(w, host, projectile, target_id, x, y, z)
}

pub fn attack_ended(w: &mut BattleWorld, host: EntityRef) {
    ch::chain_attack_attack_ended(w, host);
}
