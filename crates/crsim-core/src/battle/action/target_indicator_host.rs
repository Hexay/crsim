//! What a target indicator attack asks of its owner (a character): its clock, point and facing,
//! the finder's queries, the signal and projectile it makes, and the log. `host` is the owner;
//! CharacterEntity is the one implementor (`ch::indicator_*`).

use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::target_indicator_attack::TargetIndicatorAttackEvent;
use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_entity as ch;
use crate::pathfinding::grid_entities::EntityRef;

pub fn time_step(w: &BattleWorld, host: EntityRef, step_ms: i32) -> i32 {
    ch::indicator_time_step(w, host, step_ms)
}

pub fn active(w: &BattleWorld, host: EntityRef) -> bool {
    ch::indicator_active(w, host)
}

pub fn no_attack(w: &BattleWorld, host: EntityRef) -> bool {
    ch::indicator_no_attack(w, host)
}

pub fn owner_x(w: &BattleWorld, host: EntityRef) -> i32 {
    ch::indicator_owner_x(w, host)
}

pub fn owner_y(w: &BattleWorld, host: EntityRef) -> i32 {
    ch::indicator_owner_y(w, host)
}

pub fn owner_radius(w: &BattleWorld, host: EntityRef) -> i32 {
    ch::indicator_owner_radius(w, host)
}

pub fn facing(w: &BattleWorld, host: EntityRef) -> [i32; 2] {
    ch::indicator_facing(w, host)
}

pub fn query(w: &mut BattleWorld, host: EntityRef, radius: i32, filter: &GameObjectFilter) -> Vec<i32> {
    ch::indicator_query(w, host, radius, filter)
}

pub fn live(w: &BattleWorld, host: EntityRef, id: i32) -> bool {
    ch::indicator_live(w, host, id)
}

pub fn x(w: &BattleWorld, host: EntityRef, id: i32) -> i32 {
    ch::indicator_x(w, host, id)
}

pub fn y(w: &BattleWorld, host: EntityRef, id: i32) -> i32 {
    ch::indicator_y(w, host, id)
}

pub fn radius(w: &BattleWorld, host: EntityRef, id: i32) -> i32 {
    ch::indicator_radius(w, host, id)
}

pub fn priority(w: &BattleWorld, host: EntityRef, id: i32) -> i32 {
    ch::indicator_priority(w, host, id)
}

pub fn signal(w: &mut BattleWorld, host: EntityRef, row: &str, target_id: i32) -> i32 {
    ch::indicator_signal(w, host, row, target_id)
}

#[allow(clippy::too_many_arguments)]
pub fn launch(w: &mut BattleWorld, host: EntityRef, projectile: &str, signal_id: i32, x: i32, y: i32, z: i32) -> i32 {
    ch::indicator_launch(w, host, projectile, signal_id, x, y, z)
}

pub fn end_signal(w: &mut BattleWorld, host: EntityRef, signal_id: i32) {
    ch::indicator_end_signal(w, host, signal_id);
}

pub fn schedule(w: &mut BattleWorld, host: EntityRef, action: ActionRef, instigator_id: i32) {
    ch::indicator_schedule(w, host, action, instigator_id);
}

pub fn log(w: &mut BattleWorld, host: EntityRef, event: TargetIndicatorAttackEvent) {
    ch::indicator_log(w, host, &event);
}
