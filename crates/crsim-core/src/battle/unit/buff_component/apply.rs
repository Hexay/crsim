//! Apply (refresh or list) and the hand-over to riders, with the
//! helpers the children share. `me` is the carrier (a WorldEntity).

use std::sync::Arc;

use crate::battle::action::action_holder;
use crate::battle::data::client_17_456;
use crate::battle::data::failure::{Built, Failure};
use crate::battle::spawn::spawn_host;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::buff_data::BuffData;
use crate::battle::unit::buff_instance::{self, BuffInstance};
use crate::battle::unit::character_entity;
use crate::battle::unit::world_events::values;
use crate::battle::unit::world_observer::EventValue;
use crate::pathfinding::combat::packed_level;
use crate::pathfinding::grid_entities::EntityRef;

use super::{hook, on_listed};

/// A failure out of record or action building, thrown on inside the step.
pub(super) fn built<T>(result: Built<T>) -> T {
    match result {
        Ok(value) => value,
        Err(Failure::Unsupported(refusal)) => std::panic::panic_any(refusal),
        Err(other) => panic!("{other}"),
    }
}

/// The listed instance under `instance`'s key as it stands now, or `instance` once it is off the list.
pub(super) fn current(w: &BattleWorld, me: EntityRef, instance: &BuffInstance) -> BuffInstance {
    w.we(me)
        .buffs
        .items
        .iter()
        .find(|i| i.key == instance.key)
        .unwrap_or(instance)
        .clone()
}

/// The event rendering of an instance as the observer sees the object at the call.
pub(super) fn render(w: &BattleWorld, me: EntityRef, instance: &BuffInstance) -> EventValue {
    values::buff_instance(w, &current(w, me, instance))
}

/// The world's `buffRemoved(entity, instance)` event for an instance off the list.
pub(super) fn removed_event(w: &mut BattleWorld, me: EntityRef, instance: &BuffInstance) {
    let value = values::buff_instance(w, instance);
    let (tick, id) = (w.tick, w.base_id(me));
    w.events.buff_removed(tick, id, value);
}

pub fn apply(
    w: &mut BattleWorld,
    me: EntityRef,
    buff: Arc<BuffData>,
    time: i32,
    packed_level: i32,
    source: Option<EntityRef>,
    side: i32,
) {
    apply_with_parent(w, me, buff, time, packed_level, source, side, None);
}

#[allow(clippy::too_many_arguments)]
pub fn apply_with_parent(
    w: &mut BattleWorld,
    me: EntityRef,
    buff: Arc<BuffData>,
    time: i32,
    packed_level: i32,
    source: Option<EntityRef>,
    side: i32,
    parent: Option<EntityRef>,
) {
    apply_taking(w, me, buff, time, packed_level, source, side, parent, false);
}

#[allow(clippy::too_many_arguments)]
pub fn apply_by_own_action(
    w: &mut BattleWorld,
    me: EntityRef,
    buff: Arc<BuffData>,
    time: i32,
    packed_level: i32,
    source: Option<EntityRef>,
    side: i32,
    parent: Option<EntityRef>,
) {
    apply_taking(w, me, buff, time, packed_level, source, side, parent, true);
}

#[allow(clippy::too_many_arguments)]
pub fn apply_taking(
    w: &mut BattleWorld,
    me: EntityRef,
    buff: Arc<BuffData>,
    time: i32,
    packed_level: i32,
    source: Option<EntityRef>,
    side: i32,
    parent: Option<EntityRef>,
    rider_takes: bool,
) {
    let mut buff = buff;
    if w.we(me).made_action_holder().is_some() {
        let offered = action_holder::offer_buff(w, me, buff.name.clone());
        if offered != buff.name {
            buff = built(w.records().buff(&offered));
        }
    }
    let entity = w.we(me);
    if entity.view.building && buff.ignore_buildings {
        return;
    }
    if (entity.view.flags & entity.view.flag_bits.no_buffs()) != 0 {
        return;
    }
    // 17.456 BuffComp_add 0x12f2c3c: a death-spawn buff skips a kamikaze whose hit has ended (+0x199, set by
    // 0x12a8e94) unless it has a KamikazeTime (native Q007207: a curse landing after Ice Spirits' hit).
    if buff.death_spawn_count >= 1
        && w.as_ch(me).is_some_and(|c| c.kamikaze_hit_ended && c.entity.data.kamikaze_time_ms == 0)
        && client_17_456::plays(w.records().tables().version())
    {
        return;
    }
    // libg BuffComp_add (0x12f2c3c) adds to a rider as to anyone; only a carrier also hands over to its riders.
    if !rider_takes
        && w.as_ch(me).is_some_and(|c| c.parent.is_some())
        && !client_17_456::plays(w.records().tables().version())
    {
        crate::refuse!(
            "{} is applied to {}, a rider, other than through its parent, which is not modelled",
            buff.name,
            w.we(me).name()
        );
    }
    if w.passed_over_by_someone(&buff.name) {
        crate::refuse!("{} is a buff a character's targeting reads, which is not modelled", buff.name);
    }
    let entity = w.we(me);
    if buff.no_effect_to_crown_towers && entity.view.crown_tower {
        return;
    }
    if entity.data.ignore_buffs.contains(&buff.name) {
        return;
    }
    let level = packed_level::pack(packed_level, &buff.rarity);
    if buff.cast_id_specific_buff
        && let Some(s) = source
        && spawn_host::cast_id(w, s) == spawn_host::UNMODELLED_CAST_ID
    {
        crate::refuse!(
            "{} is applied to {} from {}, whose cast id is not modelled, which the row's CastIdSpecificBuff reads",
            buff.name,
            w.we(me).name(),
            spawn_host::name(w, s)
        );
    }
    // owner_id outlives the owner: a dead launcher's projectiles still name it.
    let launcher = source.and_then(|s| w.as_proj(s)).map_or(-1, |p| p.owner_id);
    let mut create = true;
    let mut i = w.we(me).buffs.items.len();
    while i > 0 && !buff.add_as_individual_buff {
        i -= 1;
        let instance = &w.we(me).buffs.items[i];
        let same = instance.buff.name == buff.name;
        let refresh = if buff.enable_stacking {
            same && instance.source == source
        } else if !same {
            false
        } else if buff.player_specific_buff {
            source.is_some_and(|s| instance.side == spawn_host::side(w, s))
        } else if buff.cast_id_specific_buff {
            source.is_some_and(|s| instance.cast_id == spawn_host::cast_id(w, s))
        } else {
            true
        };
        if refresh {
            let lowers = w.holder.buff_level_lowers_after_hold;
            let instance = &mut w.we_mut(me).buffs.items[i];
            let before = instance.remaining;
            let total_before = instance.total;
            let level_before = instance.packed_level;
            instance.refresh(time, level, lowers, launcher);
            let changed = instance.remaining != before
                || instance.total != total_before
                || instance.packed_level != level_before;
            let refreshed = instance.clone();
            if changed {
                let value = values::buff_instance(w, &refreshed);
                let (tick, id, source_id) = (w.tick, w.base_id(me), source.map(|s| w.base_id(s)));
                w.events.buff_refreshed(tick, id, value, before, source_id);
            }
            hook(w, me, &refreshed, refreshed.buff.on_stacked_action.as_deref(), false);
            create = false;
        }
    }
    // libg BuffComp_add 0x12f2c3c: each held death spawn buff gives way (last first), a refreshed one too.
    let mut i = if buff.death_spawn.is_some() { w.we(me).buffs.items.len() } else { 0 };
    while i > 0 {
        i -= 1;
        let old = w.we(me).buffs.items[i].buff.clone();
        if old.death_spawn.is_none() || (old.other_buff_death_spawn_allowed && buff.other_buff_death_spawn_allowed) {
            continue;
        }
        if !client_17_456::plays(w.records().tables().version()) {
            crate::refuse!(
                "{} would remove {} from {}, one death spawn buff giving way to another, which is not modelled",
                buff.name,
                old.name,
                w.we(me).name()
            );
        }
        let mut instance = w.we_mut(me).buffs.items.remove(i);
        super::on_removed(w, me, &mut instance);
        removed_event(w, me, &instance);
        create = true;
    }
    if parent.is_some() && w.we(me).buffs.items.iter().any(|i| i.parent == parent) {
        create = false;
    }
    if create {
        let key = w.next_buff_key();
        let instance = buff_instance::new_with_parent(
            w,
            key,
            buff.clone(),
            time,
            level,
            source,
            side,
            parent,
        );
        w.we_mut(me).buffs.items.push(instance.clone());
        on_listed(w, me, &instance);
        if buff.override_charge_range != 0 && w.as_ch(me).is_some() {
            let listed = current(w, me, &instance);
            character_entity::buff_charge_reset(w, me, &listed);
        }
        let listed = current(w, me, &instance);
        hook(w, me, &listed, listed.buff.on_start_action.as_deref(), true);
        crate::trace!(w, "BuffComp_add", w.base_id(me), &instance.buff.name, instance.remaining, instance.packed_level);
        let value = render(w, me, &instance);
        let (tick, id) = (w.tick, w.base_id(me));
        w.events.buff_applied(tick, id, value);
    }
    hand_over(w, me, buff, time, packed_level, source, side, parent);
}

/// Gotcha: `held` is a hash set of instance keys that buffHandedOver renders in hash order.
#[allow(clippy::too_many_arguments)]
pub fn hand_over(
    w: &mut BattleWorld,
    me: EntityRef,
    buff: Arc<BuffData>,
    time: i32,
    packed_level: i32,
    source: Option<EntityRef>,
    side: i32,
    parent: Option<EntityRef>,
) {
    let Some(carrier) = w.as_ch(me) else {
        return;
    };
    if !carrier.entity.data.spawn_attach || buff.clone_buff {
        return;
    }
    let riders = carrier.riders.clone();
    let handed = match &buff.attached_inherit_as {
        None => buff.clone(),
        Some(name) => w.buff_data(name),
    };
    for rider in riders {
        let held: Vec<String> = w.we(rider).buffs.items.iter().map(|i| i.key.clone()).collect();
        apply_taking(w, rider, handed.clone(), time, packed_level, source, side, parent, true);
        let instances: Vec<BuffInstance> = w
            .we(rider)
            .buffs
            .items
            .iter()
            .filter(|i| i.buff.name == handed.name)
            .cloned()
            .collect();
        let value = values::buff_instances(w, &instances);
        let (tick, carrier_id, rider_id) = (w.tick, w.base_id(me), w.base_id(rider));
        let source_id = source.map(|s| w.base_id(s));
        w.events.buff_handed_over(
            tick,
            carrier_id,
            rider_id,
            &handed,
            time,
            packed_level,
            source_id,
            value,
            &held,
        );
    }
}
