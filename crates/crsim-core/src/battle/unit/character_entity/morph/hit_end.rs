//! The refused hits, the Kamikaze hit's end and its drain.

use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::buff_component;
use crate::battle::unit::hit_queue;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::math::fixed_math;
use crate::pathfinding::state::state_queries::TICK_MS;

pub fn refuse_hit(w: &mut BattleWorld, me: EntityRef) {
    let e = &w.ch(me).entity;
    let data = &e.data;
    let unique = if data.unique_multiple_targets { " unique" } else { "" };
    // An attack sequence entry's number of targets stands in for the row's while it is selected.
    for entry in &data.attack_sequence.entries {
        let targets = entry.custom_multiple_targets;
        if targets >= 3 || targets >= 2 && data.unique_multiple_targets {
            crate::refuse!(
                "{} has an attack sequence entry that hits with CustomMultipleTargets {}{}, which is not modelled",
                e.name(),
                targets,
                unique
            );
        }
    }
    if data.multiple_targets >= 3
        || data.multiple_targets >= 2 && data.unique_multiple_targets
        || data.may_buff_on_damage() && data.projectile.is_none() && data.area_damage_radius >= 1
    {
        crate::refuse!(
            "{} hits with MultipleTargets {}{} and BuffOnDamage {} over {}, which are not modelled",
            e.name(),
            data.multiple_targets,
            unique,
            data.buff_on_damage.as_deref().unwrap_or("null"),
            data.area_damage_radius
        );
    }
}

pub fn hit_ended(w: &mut BattleWorld, me: EntityRef) {
    if !w.ch(me).entity.data.kamikaze {
        return;
    }
    w.ch_mut(me).kamikaze_hit_ended = true;
    let (tick, id) = (w.tick(), w.base_id(me));
    if w.ch(me).entity.data.kamikaze_time_ms != 0 {
        w.events.kamikaze_hit_ended(tick, id, false);
        return;
    }
    // A curse it carries is deleted first, so its kill makes no death spawn for it.
    buff_component::delete_death_spawns(w, me);
    let e = &w.ch(me).entity;
    if e.hit_points.as_ref().is_none_or(|hp| hp.shield > 0) {
        crate::refuse!(
            "{} ends a Kamikaze hit without hit points or with a shield, not modelled",
            e.name()
        );
    }
    w.events.kamikaze_hit_ended(tick, id, true);
    hit_queue::kamikaze_kill(w, me);
}

pub fn kamikaze_drain(w: &mut BattleWorld, me: EntityRef) {
    let c = w.ch(me);
    if c.entity.data.kamikaze_time_ms < 1 || !c.kamikaze_hit_ended {
        return;
    }
    let Some(hit_points) = c.entity.hit_points.as_ref().filter(|hp| hp.shield <= 0) else {
        crate::refuse!(
            "{} drains as a Kamikaze row without hit points or with a shield, not modelled",
            c.entity.name()
        );
    };
    let visits = c.entity.data.kamikaze_time_ms / TICK_MS;
    let share = fixed_math::div_or_zero(hit_points.maximum, visits);
    // At least one, as an unsigned comparison takes it.
    let damage = if (share as u32) > 1 { share } else { 1 };
    w.hits.kamikaze_drain(me, damage);
}
