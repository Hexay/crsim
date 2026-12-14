//! The ChainAttackHost's launches and attack end, the
//! NetAttackHost (`net_attack_*`; the accessor refuses a clone, then returns the host) and the
//! casting state's target keep; also the projectile row lookup and the indicator event rendering
//! the attack hosts share.

use std::sync::Arc;

use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::target_indicator_attack::{
    TargetIndicatorAttackEvent as IndicatorEvent, TargetIndicatorAttackFields,
};
use crate::battle::data::failure::Failure;
use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::projectile::projectile_data::ProjectileData;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::world_events::values::{b, i, ints, s, strs};
use crate::battle::unit::world_observer::EventValue;
use crate::pathfinding::grid_entities::EntityRef;

use super::attack_hosts::object;
use super::capture_hosts::targeting_claims;

/// The world records' projectile `name`; a failed lookup panics.
pub(super) fn projectile_data(w: &BattleWorld, name: &str) -> Arc<ProjectileData> {
    w.records().projectile(name).unwrap_or_else(|failure| match failure {
        Failure::Unsupported(refusal) => std::panic::panic_any(refusal),
        other => panic!("{other}"),
    })
}

/// A TargetIndicatorAttack.Event rendered as an event argument (depth 2).
pub(super) fn indicator_event_value(event: &IndicatorEvent) -> EventValue {
    match event {
        IndicatorEvent::Started { action, phase } => EventValue::obj(vec![("action", s(action)), ("phase", i(*phase))]),
        IndicatorEvent::Found { listed, found } => EventValue::obj(vec![("listed", ints(listed)), ("found", i(*found))]),
        IndicatorEvent::Signalled { target, signal, x, y, packed_level } => EventValue::obj(vec![
            ("target", i(*target)),
            ("signal", i(*signal)),
            ("x", i(*x)),
            ("y", i(*y)),
            ("packedLevel", i(*packed_level)),
        ]),
        IndicatorEvent::Shot { projectile, signal, x, y, z, aim_x, aim_y, packed_level, facing_x, facing_y } => {
            EventValue::obj(vec![
                ("projectile", i(*projectile)),
                ("signal", i(*signal)),
                ("x", i(*x)),
                ("y", i(*y)),
                ("z", i(*z)),
                ("aimX", i(*aim_x)),
                ("aimY", i(*aim_y)),
                ("packedLevel", i(*packed_level)),
                ("facingX", i(*facing_x)),
                ("facingY", i(*facing_y)),
            ])
        }
        IndicatorEvent::SignalEnded { signal } => EventValue::obj(vec![("signal", i(*signal))]),
        IndicatorEvent::Stepped { before, calls, after } => {
            EventValue::obj(vec![("before", fields_value(before)), ("calls", strs(calls)), ("after", fields_value(after))])
        }
        IndicatorEvent::Stopped { calls, after } => EventValue::obj(vec![("calls", strs(calls)), ("after", fields_value(after))]),
    }
}

fn fields_value(fields: &TargetIndicatorAttackFields) -> EventValue {
    EventValue::obj(vec![
        ("loadMs", i(fields.load_ms)),
        ("cooldownMs", i(fields.cooldown_ms)),
        ("timesMs", ints(&fields.times_ms)),
        ("signals", ints(&fields.signals)),
        ("projectiles", ints(&fields.projectiles)),
        ("stopTags", b(fields.stop_tags)),
    ])
}

pub fn chain_attack_launch_from_owner(w: &mut BattleWorld, me: EntityRef, projectile: &str, target_id: i32) -> i32 {
    let data = projectile_data(w, projectile);
    let target = object(w, target_id);
    let launched = w.launch_chain_hop(me, &data, target);
    w.base_id(launched)
}

#[allow(clippy::too_many_arguments)]
pub fn chain_attack_launch_from(w: &mut BattleWorld, me: EntityRef, projectile: &str, target_id: i32, x: i32, y: i32, z: i32) -> i32 {
    let data = projectile_data(w, projectile);
    let target = object(w, target_id);
    let launched = w.launch_chain_hop_from(me, &data, target, x, y, z);
    w.base_id(launched)
}

pub fn chain_attack_attack_ended(w: &mut BattleWorld, me: EntityRef) {
    action_holder::holder_mut(w, me);
    action_holder::attack_ended(w, me);
}

/// Its refusal of a clone.
pub fn net_attack_host(w: &BattleWorld, me: EntityRef) -> EntityRef {
    if w.ch(me).clone {
        crate::refuse!("{} is a clone running a net attack, which is not modelled", w.we(me).name());
    }
    me
}

pub fn net_attack_no_attack(w: &BattleWorld, me: EntityRef) -> bool {
    let view = &w.we(me).view;
    (view.flags & view.flag_bits.no_attack()) != 0
}

pub fn net_attack_time_step(w: &BattleWorld, me: EntityRef, step_ms: i32) -> i32 {
    w.we(me).buffs.hit_speed(step_ms)
}

pub fn net_attack_targeting_on(w: &BattleWorld, me: EntityRef) -> bool {
    targeting_claims(w, me)
}

pub fn net_attack_loaded_ms(w: &BattleWorld, me: EntityRef) -> i32 {
    let entity = w.we(me);
    entity.data.load_time_ms - entity.targeting.load_timer_ms
}

pub fn net_attack_hit_speed_ms(w: &BattleWorld, me: EntityRef) -> i32 {
    w.we(me).data.hit_speed_ms
}

pub fn net_attack_attack_time_ms(w: &BattleWorld, me: EntityRef) -> i32 {
    w.we(me).targeting.attack_timer_ms
}

pub fn net_attack_owner_x(w: &BattleWorld, me: EntityRef) -> i32 {
    w.we(me).view.x
}

pub fn net_attack_owner_y(w: &BattleWorld, me: EntityRef) -> i32 {
    w.we(me).view.y
}

pub fn net_attack_owner_radius(w: &BattleWorld, me: EntityRef) -> i32 {
    w.we(me).data.collision_radius
}

pub fn net_attack_query(w: &mut BattleWorld, me: EntityRef, radius: i32, filter: &GameObjectFilter) -> Vec<i32> {
    let mut ids = Vec::new();
    for entity in w.shape_query(me, radius, filter) {
        ids.push(w.base_id(entity));
    }
    ids
}

pub fn net_attack_x(w: &BattleWorld, _me: EntityRef, id: i32) -> i32 {
    w.we(object(w, id)).view.x
}

pub fn net_attack_y(w: &BattleWorld, _me: EntityRef, id: i32) -> i32 {
    w.we(object(w, id)).view.y
}

pub fn net_attack_held_by_other(w: &BattleWorld, me: EntityRef, id: i32, channel: i32) -> bool {
    let owner = w.base_id(me);
    // Client 17.456: a claim is a channel-0 lock in the battle's one lock manager (libg 0x12bf698 for
    // the claim and the arc pull's check, 0x12bf730 for the net's, both battle +0xd0).
    let claimed = channel == 0 && w.claims.get(&object(w, id)).is_some_and(|&until| until > w.tick);
    claimed || w.lock_held_by_other(owner, id, channel)
}

#[allow(clippy::too_many_arguments)]
pub fn net_attack_launch(w: &mut BattleWorld, me: EntityRef, projectile: &str, target_id: i32, x: i32, y: i32, z: i32) -> i32 {
    let data = projectile_data(w, projectile);
    let target = object(w, target_id);
    let launched = w.launch_chain_hop_from(me, &data, target, x, y, z);
    w.base_id(launched)
}

pub fn net_attack_schedule(w: &mut BattleWorld, me: EntityRef, action: ActionRef) {
    action_holder::holder_mut(w, me);
    action_holder::schedule_caused(w, me, action, OWN_DELAY, false, Some(me));
}

pub fn keeps_target_while_casting(w: &mut BattleWorld, me: EntityRef) -> bool {
    w.we(me).data.ability.as_ref().is_some_and(|ability| ability.keep_current_target)
}
