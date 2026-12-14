//! What a spawn guard's run reads and does on the entity that holds it; free fns over the host's
//! handle, answered by CharacterEntity's anonymous `guardHost()`.

use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_entity as ch;
use crate::pathfinding::grid_entities::EntityRef;

/// The host is always a character.
fn guard(w: &BattleWorld, host: EntityRef) -> EntityRef {
    if w.as_ch(host).is_none() {
        unreachable!("a {} is no guard host", w.slot(host).class_name());
    }
    host
}

pub fn state(w: &BattleWorld, host: EntityRef) -> i32 {
    ch::guard_state(w, guard(w, host))
}

pub fn deploy_countdown_ms(w: &BattleWorld, host: EntityRef) -> i32 {
    ch::guard_deploy_countdown_ms(w, guard(w, host))
}

pub fn cut_deploy(w: &mut BattleWorld, host: EntityRef) {
    let host = guard(w, host);
    ch::guard_cut_deploy(w, host)
}

pub fn team_sign(w: &BattleWorld, host: EntityRef) -> i32 {
    ch::guard_team_sign(w, guard(w, host))
}

pub fn spawn_area(w: &mut BattleWorld, host: EntityRef, action: &str, row: &str, phase: i32) -> i32 {
    let host = guard(w, host);
    ch::guard_spawn_area(w, host, action, row, phase)
}

pub fn end_area(w: &mut BattleWorld, host: EntityRef, id: i32) {
    let host = guard(w, host);
    ch::guard_end_area(w, host, id)
}

pub fn has_targeting(w: &BattleWorld, host: EntityRef) -> bool {
    ch::guard_has_targeting(w, guard(w, host))
}

pub fn clamp(w: &BattleWorld, host: EntityRef, x: i32, y: i32) -> [i32; 2] {
    ch::guard_clamp(w, guard(w, host), x, y)
}

pub fn charge(w: &mut BattleWorld, host: EntityRef, x: i32, y: i32) {
    let host = guard(w, host);
    ch::guard_charge(w, host, x, y)
}

pub fn stepped(w: &mut BattleWorld, host: EntityRef, charging: bool, tags: i64, done: bool, calls: &[String]) {
    let host = guard(w, host);
    ch::guard_stepped(w, host, charging, tags, done, calls)
}
