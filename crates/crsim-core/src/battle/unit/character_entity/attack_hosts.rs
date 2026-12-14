//! The TargetIndicatorHost (`indicator_*`) and the
//! ChainAttackHost (`chain_attack_*`); the chain accessor refuses a clone, then returns the host.
//! Split: net_hosts.rs holds the chain host's launches and end, then the net host,
//! and the helpers the hosts share.

use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::target_indicator_attack::TargetIndicatorAttackEvent as IndicatorEvent;
use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::pathfinding::grid_entities::EntityRef;

use super::TARGETING_SLOT;
use super::capture_hosts::targeting_claims;
use super::net_hosts::indicator_event_value;

/// Native-derived: a clone is not refused; the
/// signal and the projectile take its clone mark instead.
pub fn target_indicator_host(_w: &BattleWorld, me: EntityRef) -> EntityRef {
    me
}

pub fn indicator_time_step(w: &BattleWorld, me: EntityRef, step_ms: i32) -> i32 {
    w.we(me).buffs.hit_speed(step_ms)
}

pub fn indicator_active(w: &BattleWorld, me: EntityRef) -> bool {
    targeting_claims(w, me)
}

pub fn indicator_no_attack(w: &BattleWorld, me: EntityRef) -> bool {
    let view = &w.we(me).view;
    (view.flags & view.flag_bits.no_attack()) != 0
}

pub fn indicator_owner_x(w: &BattleWorld, me: EntityRef) -> i32 {
    w.we(me).view.x
}

pub fn indicator_owner_y(w: &BattleWorld, me: EntityRef) -> i32 {
    w.we(me).view.y
}

pub fn indicator_owner_radius(w: &BattleWorld, me: EntityRef) -> i32 {
    w.we(me).data.collision_radius
}

/// `{dirX, dirY}`
pub fn indicator_facing(w: &BattleWorld, me: EntityRef) -> [i32; 2] {
    let view = &w.we(me).view;
    [view.dir_x, view.dir_y]
}

pub fn indicator_query(w: &mut BattleWorld, me: EntityRef, radius: i32, filter: &GameObjectFilter) -> Vec<i32> {
    let mut ids = Vec::new();
    for entity in w.shape_query(me, radius, filter) {
        ids.push(w.base_id(entity));
    }
    ids
}

pub fn indicator_live(w: &BattleWorld, _me: EntityRef, id: i32) -> bool {
    w.live_object(id).is_some()
}

pub fn indicator_x(w: &BattleWorld, _me: EntityRef, id: i32) -> i32 {
    w.we(object(w, id)).view.x
}

pub fn indicator_y(w: &BattleWorld, _me: EntityRef, id: i32) -> i32 {
    w.we(object(w, id)).view.y
}

pub fn indicator_radius(w: &BattleWorld, _me: EntityRef, id: i32) -> i32 {
    w.we(object(w, id)).view.collision_radius
}

pub fn indicator_priority(w: &BattleWorld, _me: EntityRef, id: i32) -> i32 {
    w.we(object(w, id)).view.squared_distance_reduction
}

/// The signal's id
pub fn indicator_signal(w: &mut BattleWorld, me: EntityRef, row: &str, target_id: i32) -> i32 {
    let target = object(w, target_id);
    let signal = w.indicate(me, row, target);
    if w.ch(me).clone {
        w.aoe_mut(signal).mark_clone();
    }
    let (signal_id, area) = (w.base_id(signal), w.aoe(signal));
    let event = IndicatorEvent::Signalled {
        target: target_id,
        signal: signal_id,
        x: area.x,
        y: area.y,
        packed_level: area.packed_level,
    };
    indicator_log(w, me, &event);
    signal_id
}

#[allow(clippy::too_many_arguments)]
pub fn indicator_launch(w: &mut BattleWorld, me: EntityRef, projectile: &str, signal_id: i32, x: i32, y: i32, z: i32) -> i32 {
    let signal = w.live_object(signal_id).expect("a live signal");
    w.aoe(signal);
    let launched = w.launch_at_signal(me, projectile, signal, x, y, z);
    if w.ch(me).clone {
        w.proj_mut(launched).mark_clone();
    }
    let (launched_id, p) = (w.base_id(launched), w.proj(launched));
    let view = &w.we(me).view;
    let event = IndicatorEvent::Shot {
        projectile: launched_id,
        signal: signal_id,
        x: p.x,
        y: p.y,
        z: p.z,
        aim_x: p.aim_x,
        aim_y: p.aim_y,
        packed_level: p.packed_level,
        facing_x: view.dir_x,
        facing_y: view.dir_y,
    };
    indicator_log(w, me, &event);
    launched_id
}

pub fn indicator_end_signal(w: &mut BattleWorld, me: EntityRef, signal_id: i32) {
    let signal = w.live_object(signal_id).expect("a live signal");
    w.aoe_mut(signal).end();
    indicator_log(w, me, &IndicatorEvent::SignalEnded { signal: signal_id });
}

pub fn indicator_schedule(w: &mut BattleWorld, me: EntityRef, action: ActionRef, instigator_id: i32) {
    // The signal and the projectile are still waiting to be admitted as they cause it.
    let cause = w.live_or_queued(instigator_id);
    let instigator = match cause.map(|c| (c, matches!(w.slot(c), Slot::Projectile(_)), matches!(w.slot(c), Slot::AreaEffect(_)))) {
        Some((c, true, _)) => {
            action_holder::holder_mut(w, c);
            c
        }
        Some((c, _, true)) => c,
        _ => panic!("ClassCast: instigator {instigator_id} is no AreaEffectEntity"),
    };
    action_holder::holder_mut(w, me);
    action_holder::schedule_caused(w, me, action, OWN_DELAY, false, Some(instigator));
}

pub fn indicator_log(w: &mut BattleWorld, me: EntityRef, event: &IndicatorEvent) {
    let (tick, id) = (w.tick(), w.base_id(me));
    w.events.target_indicator_logged(tick, id, indicator_event_value(event));
}

pub(super) fn object(w: &BattleWorld, id: i32) -> EntityRef {
    let entity = w.live_object(id).unwrap_or_else(|| panic!("NullPointer: no live object {id}"));
    w.we(entity);
    entity
}

/// Its refusal of a clone.
pub fn chain_attack_host(w: &BattleWorld, me: EntityRef) -> EntityRef {
    if w.ch(me).clone {
        crate::refuse!("{} is a clone running a chain projectile attack, which is not modelled", w.we(me).name());
    }
    me
}

pub fn chain_attack_owner_x(w: &BattleWorld, me: EntityRef) -> i32 {
    w.we(me).view.x
}

pub fn chain_attack_owner_y(w: &BattleWorld, me: EntityRef) -> i32 {
    w.we(me).view.y
}

pub fn chain_attack_owner_z(w: &BattleWorld, me: EntityRef) -> i32 {
    w.we(me).view.z
}

pub fn chain_attack_owner_radius(w: &BattleWorld, me: EntityRef) -> i32 {
    w.we(me).data.collision_radius
}

pub fn chain_attack_attacking_or_no_attack(w: &BattleWorld, me: EntityRef) -> bool {
    let view = &w.we(me).view;
    (view.flags & (view.flag_bits.attacking() | view.flag_bits.no_attack())) != 0
}

pub fn chain_attack_targeting_on(w: &BattleWorld, me: EntityRef) -> bool {
    w.we(me).base.is_active(TARGETING_SLOT)
}

pub fn chain_attack_time_step(w: &BattleWorld, me: EntityRef, step_ms: i32) -> i32 {
    w.we(me).buffs.hit_speed(step_ms)
}

pub fn chain_attack_live(w: &BattleWorld, _me: EntityRef, id: i32) -> bool {
    w.live_object(id).is_some()
}

pub fn chain_attack_x(w: &BattleWorld, _me: EntityRef, id: i32) -> i32 {
    w.we(object(w, id)).view.x
}

pub fn chain_attack_y(w: &BattleWorld, _me: EntityRef, id: i32) -> i32 {
    w.we(object(w, id)).view.y
}

pub fn chain_attack_z(w: &BattleWorld, _me: EntityRef, id: i32) -> i32 {
    w.we(object(w, id)).view.z
}

/// `{x, y, z}`
pub fn chain_attack_projectile_aim(w: &BattleWorld, _me: EntityRef, id: i32) -> [i32; 3] {
    let projectile = w.proj(w.live_object(id).expect("a live projectile"));
    if let Some(target) = projectile.target.filter(|_| projectile.data.homing) {
        let view = &w.we(target).view;
        return [view.x, view.y, view.z];
    }
    [projectile.aim_x, projectile.aim_y, projectile.aim_z]
}

pub fn chain_attack_centre_query(w: &mut BattleWorld, me: EntityRef, x: i32, y: i32, radius: i32, filter: &GameObjectFilter) -> Vec<i32> {
    let mut ids = Vec::new();
    for entity in w.centre_query(me, x, y, radius, filter) {
        ids.push(w.base_id(entity));
    }
    ids
}

pub fn chain_attack_priority(w: &BattleWorld, _me: EntityRef, id: i32) -> i32 {
    w.we(object(w, id)).view.squared_distance_reduction
}
