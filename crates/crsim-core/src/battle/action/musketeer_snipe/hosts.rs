//! `MusketeerSnipe.Host`: the `host_*` fns over the host's handle (the owner); CharacterEntity
//! is the one implementor (`ch::snipe_*`).

use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_entity as ch;
use crate::pathfinding::grid_entities::EntityRef;

pub fn host_targeting_on(w: &BattleWorld, host: EntityRef) -> bool {
    ch::snipe_targeting_on(w, host)
}

pub fn host_lock_target_tagged(w: &BattleWorld, host: EntityRef) -> bool {
    ch::snipe_lock_target_tagged(w, host)
}

pub fn host_reference_locked_by_buff(w: &BattleWorld, host: EntityRef) -> bool {
    ch::snipe_reference_locked_by_buff(w, host)
}

pub fn host_hits_stopped(w: &BattleWorld, host: EntityRef) -> bool {
    ch::snipe_hits_stopped(w, host)
}

pub fn host_candidates(
    w: &mut BattleWorld,
    host: EntityRef,
    half_width: i32,
    half_length: i32,
    minimum_range: i32,
    filter: &GameObjectFilter,
) -> Vec<i32> {
    ch::snipe_candidates(w, host, half_width, half_length, minimum_range, filter)
}

pub fn host_validates(w: &mut BattleWorld, host: EntityRef, id: i32, take_mode: bool) -> bool {
    ch::snipe_validates(w, host, id, take_mode)
}

pub fn host_x(w: &BattleWorld, host: EntityRef, id: i32) -> i32 {
    ch::snipe_x_of(w, host, id)
}

pub fn host_radius(w: &BattleWorld, host: EntityRef, id: i32) -> i32 {
    ch::snipe_radius_of(w, host, id)
}

pub fn host_own_x(w: &BattleWorld, host: EntityRef) -> i32 {
    ch::snipe_x(w, host)
}

pub fn host_own_radius(w: &BattleWorld, host: EntityRef) -> i32 {
    ch::snipe_radius(w, host)
}

pub fn host_squared_distance(w: &BattleWorld, host: EntityRef, id: i32) -> i32 {
    ch::snipe_squared_distance(w, host, id)
}

pub fn host_reference(w: &BattleWorld, host: EntityRef) -> i32 {
    ch::snipe_reference(w, host)
}

pub fn host_in_row_reach(w: &BattleWorld, host: EntityRef, id: i32) -> bool {
    ch::snipe_in_row_reach(w, host, id)
}

pub fn host_take(w: &mut BattleWorld, host: EntityRef, id: i32) {
    ch::snipe_take(w, host, id);
}

pub fn host_drop_reference(w: &mut BattleWorld, host: EntityRef) {
    ch::snipe_drop_reference(w, host);
}

pub fn host_raise_lock_target(w: &mut BattleWorld, host: EntityRef) {
    ch::snipe_raise_lock_target(w, host);
}
