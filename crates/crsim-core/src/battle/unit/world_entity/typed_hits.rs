//! The attack-sequence answers, buffs an action spawns, kills, typed and action hits, drains,
//! variables and the registration and removal hooks. `damage_at` is in world_entity.rs.
//! Split: takes.rs holds the drain's hits.

use crate::battle::action::berserk::Event as BerserkEvent;
use crate::battle::action::action_ref::TreeId;
use crate::battle::action::damage_type::DamageType;
use crate::battle::action::take_damage::Damage as TakeDamageDamage;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::battle::unit::character_entity;
use crate::battle::unit::hit_queue;
use crate::battle::unit::world_events::values;
use crate::pathfinding::combat::hit_points::HitPoints;
use crate::pathfinding::grid_entities::EntityRef;

use super::{WorldEntity, refuse_reflect};

impl WorldEntity {
    pub fn set_instant_hit(&mut self) {
        self.targeting.instant_hit = true;
    }

    pub fn attack_sequence_index(&self) -> i32 {
        self.targeting.attack_sequence_index
    }

    pub fn action_unit_global_id(&self) -> i32 {
        self.data.global_id
    }

    pub fn king_tower(&self) -> bool {
        self.data.king
    }

    pub fn kill_amount(&self) -> i32 {
        self.hit_points.as_ref().map_or(0, |hp| hp.hit_points)
    }

    pub fn set_variable(&mut self, key: i32, value: i32) {
        self.variables.insert(key, value);
    }
}

pub fn set_attack_sequence_index(w: &mut BattleWorld, me: EntityRef, index: i32, even_if_combat_disabled: bool) {
    let e = w.we_mut(me);
    if !even_if_combat_disabled && !e.base.is_active(0) {
        return;
    }
    if index < 0 {
        crate::refuse!(
            "{} was given the attack sequence index {index}, which is not established",
            e.name()
        );
    }
    if e.data.attack_sequence.order.len() > index as usize {
        e.targeting.attack_sequence_index = index;
    }
}

pub fn reset_hit_in_progress(w: &mut BattleWorld, me: EntityRef, even_if_combat_disabled: bool) {
    let e = w.we_mut(me);
    if !even_if_combat_disabled && !e.base.is_active(0) {
        return;
    }
    e.targeting.hit_in_progress = false;
}

pub fn berserked(w: &mut BattleWorld, me: EntityRef, event: BerserkEvent, before: i32, index: i32) {
    let event = values::s(match event {
        BerserkEvent::Start => "START",
        BerserkEvent::Notice => "NOTICE",
    });
    let (tick, id) = (w.tick(), w.base_id(me));
    w.events.berserked(tick, id, event, before, index);
}

pub fn instigator_checked(w: &mut BattleWorld, me: EntityRef, action: &str, instigator: Option<EntityRef>, scheduled: Option<&str>) {
    let (tick, id) = (w.tick(), w.base_id(me));
    let instigator = instigator.map(|i| w.base_id(i));
    w.events.instigator_checked(tick, id, action, instigator, scheduled);
}

pub fn effective_level(packed: i32) -> i32 {
    ((packed >> 8) & 0xff) + i32::from(packed as i8)
}

pub fn spawn_buff(w: &mut BattleWorld, me: EntityRef, action: &str, buff: &str, time_ms: i32, source: Option<EntityRef>) {
    spawn_buff_parented(w, me, action, buff, time_ms, source, false);
}

/// Every ActionOwner class is a SpawnHost and a BattleEntity, so only a null source is refused;
/// without a parent this is the 5-argument world call, with no parent.
#[allow(clippy::too_many_arguments)]
pub fn spawn_buff_parented(
    w: &mut BattleWorld,
    me: EntityRef,
    action: &str,
    buff: &str,
    time_ms: i32,
    source: Option<EntityRef>,
    source_as_parent: bool,
) {
    let Some(host) = source else {
        crate::refuse!("{action} puts a buff on {} from no object, which is not modelled", w.we(me).name());
    };
    if source_as_parent {
        w.spawn_buff_parented(me, action, buff, time_ms, host, host);
    } else {
        w.spawn_buff(me, action, buff, time_ms, host);
    }
}

pub fn kill_by(w: &mut BattleWorld, me: EntityRef, killer: Option<EntityRef>) {
    let killer = killer.filter(|k| w.as_we(*k).is_some());
    hit_queue::kill(w, me, killer);
}

/// `tree`: the adopted tree `kind`'s actions are in.
pub fn queue_typed_hit(
    w: &mut BattleWorld,
    me: EntityRef,
    source: Option<EntityRef>,
    amount: i32,
    kind: &DamageType,
    tree: Option<TreeId>,
) {
    if let Some(s) = source
        && !matches!(w.slot(s), Slot::Tower(_) | Slot::Character(_) | Slot::AreaEffect(_))
    {
        refuse_reflect(w, me, "a typed hit");
    }
    let source = source.filter(|s| w.as_we(*s).is_some());
    hit_queue::queue_typed_hit_in(w, source, me, kind.clone(), tree, amount);
}

pub fn queue_action_damage(
    w: &mut BattleWorld,
    me: EntityRef,
    source: Option<EntityRef>,
    damage: &TakeDamageDamage,
    added: i32,
) {
    hit_queue::queue_action_damage(w, source, me, damage, added);
}

pub fn variable(w: &BattleWorld, me: EntityRef, key: i32) -> i32 {
    w.we(me).variables.get(&key).copied().unwrap_or_else(|| w.variable_start(key))
}

pub fn removal_requested(w: &mut BattleWorld, me: EntityRef) -> bool {
    match w.slot(me) {
        Slot::Character(_) => character_entity::removal_requested(w, me),
        _ => removal_requested_base(w, me),
    }
}

pub fn removal_requested_base(_w: &mut BattleWorld, _me: EntityRef) -> bool {
    false
}

pub fn on_registered(w: &mut BattleWorld, me: EntityRef) {
    match w.slot(me) {
        Slot::Character(_) => character_entity::on_registered(w, me),
        _ => on_registered_base(w, me),
    }
}

pub fn on_registered_base(w: &mut BattleWorld, me: EntityRef) {
    w.we_mut(me).on_registered();
}

pub fn is_removable(w: &mut BattleWorld, me: EntityRef) -> bool {
    match w.slot(me) {
        Slot::Tower(t) => t.is_removable(),
        _ => is_removable_base(w, me),
    }
}

pub fn is_removable_base(w: &mut BattleWorld, me: EntityRef) -> bool {
    let requested = removal_requested(w, me);
    HitPoints::removable(requested, w.we(me).hit_points.as_ref())
}
