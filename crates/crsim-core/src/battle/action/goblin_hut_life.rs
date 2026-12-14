//! What a Goblin Hut's life state asks of its owner: its point and reach, the finder's queries,
//! its clock, the arena, the spawn and the log. `host` is the owner, answered by CharacterEntity's
//! anonymous `goblinHutLife()`.

use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::goblin_hut_life_state::GoblinHutLifeStateEvent;
use crate::battle::data::client_17_456;
use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_entity as ch;
use crate::pathfinding::grid_entities::EntityRef;

/// The host is always a character.
fn hut(w: &BattleWorld, host: EntityRef) -> EntityRef {
    if w.as_ch(host).is_none() {
        unreachable!("a {} is no goblin hut life host", w.slot(host).class_name());
    }
    host
}

pub fn owner_x(w: &BattleWorld, host: EntityRef) -> i32 {
    ch::goblin_hut_owner_x(w, hut(w, host))
}

pub fn owner_y(w: &BattleWorld, host: EntityRef) -> i32 {
    ch::goblin_hut_owner_y(w, hut(w, host))
}

pub fn reach(w: &BattleWorld, host: EntityRef) -> i32 {
    ch::goblin_hut_reach(w, hut(w, host))
}

pub fn query(w: &mut BattleWorld, host: EntityRef, radius: i32, filter: &GameObjectFilter) -> Vec<i32> {
    let host = hut(w, host);
    ch::goblin_hut_query(w, host, radius, filter)
}

pub fn live(w: &BattleWorld, host: EntityRef, id: i32) -> bool {
    ch::goblin_hut_live(w, hut(w, host), id)
}

pub fn x(w: &BattleWorld, host: EntityRef, id: i32) -> i32 {
    ch::goblin_hut_x(w, hut(w, host), id)
}

pub fn y(w: &BattleWorld, host: EntityRef, id: i32) -> i32 {
    ch::goblin_hut_y(w, hut(w, host), id)
}

pub fn radius(w: &BattleWorld, host: EntityRef, id: i32) -> i32 {
    ch::goblin_hut_radius(w, hut(w, host), id)
}

pub fn valid(w: &BattleWorld, host: EntityRef, id: i32) -> bool {
    ch::goblin_hut_valid(w, hut(w, host), id)
}

pub fn active(w: &BattleWorld, host: EntityRef) -> bool {
    ch::goblin_hut_active(w, hut(w, host))
}

pub fn spawn_speed(w: &BattleWorld, host: EntityRef, step_ms: i32) -> i32 {
    ch::goblin_hut_spawn_speed(w, hut(w, host), step_ms)
}

/// A null action schedules nothing
/// (CharacterEntity:4711), so the character's fn sees only a present one.
pub fn schedule(w: &mut BattleWorld, host: EntityRef, action: Option<ActionRef>) {
    let host = hut(w, host);
    if let Some(action) = action {
        ch::goblin_hut_schedule(w, host, action);
    }
}

pub fn arena_width(w: &BattleWorld, host: EntityRef) -> i32 {
    ch::goblin_hut_arena_width(w, hut(w, host))
}

pub fn arena_height(w: &BattleWorld, host: EntityRef) -> i32 {
    ch::goblin_hut_arena_height(w, hut(w, host))
}

pub fn relocated(w: &mut BattleWorld, host: EntityRef, x: i32, y: i32) -> [i32; 2] {
    ch::goblin_hut_relocated(w, hut(w, host), x, y)
}

/// 17.456 0x12aaac8: the owner's facing toward the object, normalized to 256.
pub fn face(w: &mut BattleWorld, host: EntityRef, id: i32) {
    if !w.records.as_ref().is_some_and(|r| client_17_456::plays(r.tables().version())) {
        return;
    }
    let (x, y) = (self::x(w, host, id), self::y(w, host, id));
    let host = hut(w, host);
    w.ch_mut(host).face_toward(x, y);
}

pub fn spawn(w: &mut BattleWorld, host: EntityRef, row: &str, x: i32, y: i32) {
    let host = hut(w, host);
    ch::goblin_hut_spawn(w, host, row, x, y)
}

pub fn log(w: &mut BattleWorld, host: EntityRef, event: GoblinHutLifeStateEvent) {
    let host = hut(w, host);
    ch::goblin_hut_log(w, host, &event)
}
