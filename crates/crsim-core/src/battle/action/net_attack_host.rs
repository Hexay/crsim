//! What a Hunter's net attack reads and does on the character that holds it; free fns over the
//! host's handle. CharacterEntity is the one implementor (`ch::net_attack_*`).

use crate::battle::action::action_ref::ActionRef;
use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_entity as ch;
use crate::pathfinding::grid_entities::EntityRef;

pub fn no_attack(w: &BattleWorld, host: EntityRef) -> bool {
    ch::net_attack_no_attack(w, host)
}

pub fn time_step(w: &BattleWorld, host: EntityRef, step_ms: i32) -> i32 {
    ch::net_attack_time_step(w, host, step_ms)
}

pub fn targeting_on(w: &BattleWorld, host: EntityRef) -> bool {
    ch::net_attack_targeting_on(w, host)
}

pub fn loaded_ms(w: &BattleWorld, host: EntityRef) -> i32 {
    ch::net_attack_loaded_ms(w, host)
}

pub fn hit_speed_ms(w: &BattleWorld, host: EntityRef) -> i32 {
    ch::net_attack_hit_speed_ms(w, host)
}

pub fn attack_time_ms(w: &BattleWorld, host: EntityRef) -> i32 {
    ch::net_attack_attack_time_ms(w, host)
}

pub fn owner_x(w: &BattleWorld, host: EntityRef) -> i32 {
    ch::net_attack_owner_x(w, host)
}

pub fn owner_y(w: &BattleWorld, host: EntityRef) -> i32 {
    ch::net_attack_owner_y(w, host)
}

pub fn owner_radius(w: &BattleWorld, host: EntityRef) -> i32 {
    ch::net_attack_owner_radius(w, host)
}

pub fn query(w: &mut BattleWorld, host: EntityRef, radius: i32, filter: &GameObjectFilter) -> Vec<i32> {
    ch::net_attack_query(w, host, radius, filter)
}

pub fn x(w: &BattleWorld, host: EntityRef, id: i32) -> i32 {
    ch::net_attack_x(w, host, id)
}

pub fn y(w: &BattleWorld, host: EntityRef, id: i32) -> i32 {
    ch::net_attack_y(w, host, id)
}

pub fn held_by_other(w: &BattleWorld, host: EntityRef, id: i32, channel: i32) -> bool {
    ch::net_attack_held_by_other(w, host, id, channel)
}

#[allow(clippy::too_many_arguments)]
pub fn launch(
    w: &mut BattleWorld,
    host: EntityRef,
    projectile: &str,
    target_id: i32,
    x: i32,
    y: i32,
    z: i32,
) -> i32 {
    ch::net_attack_launch(w, host, projectile, target_id, x, y, z)
}

pub fn schedule(w: &mut BattleWorld, host: EntityRef, action: ActionRef) {
    ch::net_attack_schedule(w, host, action);
}
