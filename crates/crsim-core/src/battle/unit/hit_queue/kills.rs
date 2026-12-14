//! Kills (action, Kamikaze, circle, clearing), the drain of a
//! tiebreak, and the queued shares of a character's or a projectile's area.

use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::buff_component;
use crate::battle::unit::character_entity;
use crate::battle::unit::world_entity;
use crate::pathfinding::combat::damage_result::DamageResult;
use crate::pathfinding::grid_entities::EntityRef;

use super::reflect::hit_points_of_present;
use super::{
    entity_of, hit_points_of, reference_drop, reflect, ActionKillDue, AreaHitDue, CircleKillDue,
    ClearingKillDue, HitQueue, KamikazeDrainDue, KamikazeKillDue, ProjectileAreaHitDue, QueuedHit,
};

impl HitQueue {
    pub fn kamikaze_drain(&mut self, unit: EntityRef, damage: i32) {
        self.queued_hits.push(QueuedHit::KamikazeDrain(KamikazeDrainDue { unit, damage }));
    }

    pub fn deal_area_damage(
        &mut self,
        attacker: EntityRef,
        victim: EntityRef,
        damage: i32,
        hit_id: i32,
    ) -> DamageResult {
        self.queued_hits.push(QueuedHit::Area(AreaHitDue { attacker, victim, damage, hit_id }));
        DamageResult::NOTHING
    }

    pub fn deal_projectile_area_damage(
        &mut self,
        projectile: EntityRef,
        victim: EntityRef,
        damage: i32,
        hit_id: i32,
    ) -> DamageResult {
        self.queued_hits.push(QueuedHit::ProjectileArea(ProjectileAreaHitDue {
            projectile,
            victim,
            damage,
            hit_id,
        }));
        DamageResult::NOTHING
    }
}

pub fn kill(w: &mut BattleWorld, target: EntityRef, killer: Option<EntityRef>) {
    // Native-derived (evo Skeleton Army spectrals, offB-27/29/30/31).
    let last_drain = if w.hits.late_drain { w.hits.late_drained_tick } else { w.hits.drained_tick };
    if w.hits.refuse_kill_after_drain && last_drain == Some(w.tick) {
        crate::refuse!(
            "an action kills {} after the tick's hits are dealt; client 17.456 applies such a kill \
             on the same tick and crsim a tick later, not modelled",
            w.we(target).data.name
        );
    }
    let amount = w.we(target).kill_amount();
    w.hits.queued_hits.push(QueuedHit::ActionKill(ActionKillDue { target, killer, amount }));
}

pub fn kill_now(w: &mut BattleWorld, target: EntityRef, killer: Option<EntityRef>, amount: i32) {
    let before = hit_points_of(w, target);
    let result = world_entity::take_kill_by(w, target, amount, None, killer);
    let id = w.base_id(target);
    w.events.damage_dealt(w.tick, id, before, &result);
    if result.died {
        world_entity::die(w, target, killer);
    }
}

pub fn kamikaze_kill(w: &mut BattleWorld, unit: EntityRef) {
    let amount = w.we(unit).kill_amount();
    w.hits.queued_hits.push(QueuedHit::KamikazeKill(KamikazeKillDue { unit, amount }));
}

pub fn kamikaze_kill_now(w: &mut BattleWorld, unit: EntityRef, amount: i32) {
    // Native-derived: a curse landing between the hit's end and this kill spawns nothing
    // (221204 t2551).
    if w.hits.kamikaze_kill_deletes_death_spawns {
        buff_component::delete_death_spawns(w, unit);
    }
    let before = hit_points_of_present(w, unit);
    let result = world_entity::take_kill_by(w, unit, amount, Some(unit), Some(unit));
    let id = w.base_id(unit);
    w.events.kamikaze_killed(w.tick, id, before, &result);
    if result.died {
        world_entity::die(w, unit, Some(unit));
    }
}

pub fn kamikaze_drain_now(w: &mut BattleWorld, unit: EntityRef, damage: i32) {
    let damage = if w.records.as_ref().is_some_and(|r| crate::battle::data::client_17_456::plays(r.tables().version())) {
        self_source_scaled(w, unit, damage)
    } else {
        damage
    };
    let before = hit_points_of_present(w, unit);
    let result = world_entity::take_kamikaze_drain(w, unit, damage);
    let id = w.base_id(unit);
    w.events.kamikaze_drained(w.tick, id, damage, before, &result);
    if result.died {
        world_entity::die(w, unit, Some(unit));
    }
}

/// HitpointComp_takeHit 0x12fd0dc: an untyped hit is scaled by its source's damage percent (BuffComp +0x38),
/// then by its crown-tower percent (+0x3c) on a crown-tower target, each floored at 1. The drain's source is the
/// drainer.
fn self_source_scaled(w: &BattleWorld, unit: EntityRef, damage: i32) -> i32 {
    let e = w.we(unit);
    let mut out = (e.buffs.damage_percent() * damage / 100).max(1);
    if e.target_view.crown_tower_target {
        out = (e.buffs.crown_tower_damage_percent() * out / 100).max(1);
    }
    out
}

pub fn circle_kill(w: &mut BattleWorld, target: EntityRef, radius: i32) {
    let amount = w.we(target).kill_amount();
    w.hits.queued_hits.push(QueuedHit::CircleKill(CircleKillDue { target, radius, amount }));
}

pub fn circle_kill_now(w: &mut BattleWorld, target: EntityRef, radius: i32, amount: i32) {
    let result = world_entity::take_kill_by(w, target, amount, None, None);
    let id = w.base_id(target);
    w.events.circle_killed(w.tick, id, radius);
    if result.died {
        world_entity::die(w, target, None);
    }
}

pub fn clearing_kill(w: &mut BattleWorld, target: EntityRef) {
    character_entity::resume(w, target);
    let amount = w.we(target).kill_amount();
    w.hits.queued_hits.push(QueuedHit::ClearingKill(ClearingKillDue { target, amount }));
}

pub fn clearing_kill_now(w: &mut BattleWorld, target: EntityRef, amount: i32) {
    let result = world_entity::take_kill_by(w, target, amount, None, None);
    let id = w.base_id(target);
    w.events.clearing_killed(w.tick, id);
    if result.died {
        world_entity::die(w, target, None);
    }
}

pub fn drain(w: &mut BattleWorld, target: EntityRef, damage: i32) {
    let result = world_entity::take_drain_in(w, target, damage);
    let (id, hit_points) = (w.base_id(target), hit_points_of_present(w, target));
    w.events.drained(w.tick, id, damage, hit_points, result.died);
    if result.died {
        world_entity::die(w, target, None);
    }
}

pub fn deal_area_damage_now(
    w: &mut BattleWorld,
    attacker: EntityRef,
    victim: EntityRef,
    damage: i32,
    hit_id: i32,
) -> DamageResult {
    if entity_of(w, victim) != Some(victim) {
        return DamageResult::NOTHING;
    }
    // A character's area carries no dedupe id and no direction.
    let before = hit_points_of(w, victim);
    let result =
        world_entity::take_damage_from(w, victim, damage, 0, 0, 0, false, Some(attacker), Some(attacker));
    reflect(w, victim, Some(attacker), before, result, 0, 0);
    let (attacker_id, victim_id) = (w.base_id(attacker), w.base_id(victim));
    w.events.area_hit(w.tick, attacker_id, victim_id, damage, hit_id, &result);
    if result.died {
        world_entity::die(w, victim, Some(attacker));
    } else if result.landed {
        reference_drop(w, Some(attacker), victim, false);
    }
    result
}
