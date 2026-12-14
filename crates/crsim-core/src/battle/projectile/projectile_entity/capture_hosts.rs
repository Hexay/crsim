//! The projectile's CaptureHost over the
//! projectile; its methods are these `capture_host_*` fns, which `capture_host` dispatches to.

use super::{action_holder, build_own};
use crate::battle::action::action_holder::{self as holders, OWN_DELAY};
use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::world_entity;
use crate::pathfinding::grid_entities::EntityRef;

pub fn capture_host_owner(_w: &BattleWorld, me: EntityRef) -> EntityRef {
    me
}

pub fn capture_host_id(w: &BattleWorld, me: EntityRef) -> i32 {
    w.base_id(me)
}

pub fn capture_host_name(w: &BattleWorld, me: EntityRef) -> String {
    w.proj(me).name()
}

pub fn capture_host_x(w: &BattleWorld, me: EntityRef) -> i32 {
    w.proj(me).x
}

pub fn capture_host_y(w: &BattleWorld, me: EntityRef) -> i32 {
    w.proj(me).y
}

pub fn capture_host_action_holder(_w: &BattleWorld, me: EntityRef) -> EntityRef {
    me
}

pub fn capture_host_claims(_w: &BattleWorld, _me: EntityRef) -> bool {
    true
}

pub fn capture_host_query(
    w: &mut BattleWorld,
    me: EntityRef,
    radius: i32,
    filter: &GameObjectFilter,
) -> Vec<EntityRef> {
    w.capture_query(me, radius, filter)
}

pub fn capture_host_passes(
    w: &mut BattleWorld,
    me: EntityRef,
    unit: EntityRef,
    filter: &GameObjectFilter,
) -> bool {
    w.capture_passes(me, unit, filter)
}

pub fn capture_host_buff(
    w: &mut BattleWorld,
    me: EntityRef,
    unit: EntityRef,
    buff: &str,
    time_ms: i32,
) {
    w.capture_buff(me, unit, buff, time_ms);
}

pub fn capture_host_schedule_on_owner(
    w: &mut BattleWorld,
    me: EntityRef,
    cause: EntityRef,
    action: &str,
) {
    let holder = action_holder(w, me);
    let built = build_own(w, me, action);
    let cause = world_entity::action_holder(w, cause);
    holders::schedule_caused(w, holder, built, OWN_DELAY, false, Some(cause));
}

pub fn capture_host_has_capture(_w: &mut BattleWorld, _me: EntityRef) {}

pub fn capture_host_hit_step(_w: &BattleWorld, _me: EntityRef, step_ms: i32) -> i32 {
    step_ms
}

pub fn capture_host_hit(w: &mut BattleWorld, me: EntityRef, unit: EntityRef, _damage_per_hit: i32) {
    crate::refuse!("{} hits its capture {}, not modelled", w.proj(me).name(), w.we(unit).name());
}
