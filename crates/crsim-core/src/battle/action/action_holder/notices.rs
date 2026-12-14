//! The notices to every running instance, each in list order.
//! Gotcha: a notice goes to a copy of the list, so an instance removed by an earlier notice still
//! hears it; dispatch here goes by serial (action_instance::hooks), which skips a removed one.

use super::holder;
use crate::battle::action::action_instance as instance;
use crate::battle::action::damage_heard::DamageHeard;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

/// `new ArrayList<>(running)`: the listed serials as they stand.
fn serials(w: &BattleWorld, h: EntityRef) -> Vec<u32> {
    holder(w, h).map_or_else(Vec::new, |x| x.running.iter().map(|i| i.serial).collect())
}

pub fn damage_heard(w: &mut BattleWorld, holder: EntityRef, hit: &mut DamageHeard) {
    for serial in serials(w, holder).into_iter().rev() {
        instance::damage_heard(w, holder, serial, hit);
    }
}

pub fn attack_ended(w: &mut BattleWorld, holder: EntityRef) {
    for serial in serials(w, holder) {
        instance::attack_ended(w, holder, serial);
    }
}

pub fn child_spawned(w: &mut BattleWorld, holder: EntityRef, child_id: i32) {
    for serial in serials(w, holder).into_iter().rev() {
        instance::child_spawned(w, holder, serial, child_id);
    }
}

pub fn reference_stored(w: &mut BattleWorld, holder: EntityRef, reference_id: i32) {
    for serial in serials(w, holder).into_iter().rev() {
        instance::reference_stored(w, holder, serial, reference_id);
    }
}

pub fn object_left(w: &mut BattleWorld, holder: EntityRef, left_id: i32) {
    for serial in serials(w, holder) {
        instance::object_left(w, holder, serial, left_id);
    }
}

pub fn offer_buff(w: &mut BattleWorld, holder: EntityRef, buff: String) -> String {
    let mut offered = buff;
    let mut i = super::holder(w, holder).map_or(0, |x| x.running.len());
    while i > 0 {
        i -= 1;
        let serial = super::holder(w, holder).expect("a listed run's holder").running[i].serial;
        offered = instance::offered_buff(w, holder, serial, offered);
    }
    offered
}

pub fn ability_paid(w: &mut BattleWorld, holder: EntityRef, unit: EntityRef) {
    for serial in serials(w, holder).into_iter().rev() {
        instance::ability_paid(w, holder, serial, unit);
    }
}

pub fn leaving(w: &mut BattleWorld, holder: EntityRef) {
    for serial in serials(w, holder).into_iter().rev() {
        instance::owner_leaving(w, holder, serial);
    }
}

pub fn released(w: &mut BattleWorld, holder: EntityRef) {
    for serial in serials(w, holder) {
        instance::stop(w, holder, serial);
    }
}
