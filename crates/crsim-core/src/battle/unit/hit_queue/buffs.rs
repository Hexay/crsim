//! A capture's hit, the buff on damage, a projectile's buff, a
//! deflected hit, a buff's damage over time and heal, and an area effect's direct hit.

use crate::battle::action::counter;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::buff_component;
use crate::battle::unit::buff_instance::BuffInstance;
use crate::battle::unit::world_entity;
use crate::battle::unit::world_events::values;
use crate::pathfinding::combat::damage_result::DamageResult;
use crate::pathfinding::grid_entities::EntityRef;

use super::area_hits::with_entry_reduction;
use super::reflect::hit_points_of_present;
use super::{
    entity_of, hit_points_of, reference_drop, reflect, BuffHealDue, BuffHitDue, CaptureHitDue, HitQueue, QueuedHit,
    TravellingHitDue,
};

impl HitQueue {
    pub fn capture_hit(&mut self, owner: EntityRef, unit: EntityRef, damage: i32) {
        self.queued_hits.push(QueuedHit::Capture(CaptureHitDue { owner, unit, damage }));
    }

    pub fn queue_deflected_hit(&mut self, projectile: EntityRef, parent: EntityRef, damage: i32, hit_id: i32) {
        self.queued_hits.push(QueuedHit::Travelling(TravellingHitDue {
            projectile,
            target: parent,
            damage,
            hit_id,
            direction_x: 0,
            direction_y: 0,
            deflection: true,
        }));
    }

    pub fn deal_buff_damage(
        &mut self,
        target: EntityRef,
        buff: &BuffInstance,
        damage: i32,
        queued_reduction: Option<i32>,
    ) {
        self.queued_hits.push(QueuedHit::Buff(BuffHitDue {
            target,
            buff_key: buff.key.clone(),
            buff: buff.clone(),
            damage,
            source: buff.source,
            side: buff.side,
            queued_reduction,
        }));
    }
}

pub fn drain_buff_on_damage(
    w: &mut BattleWorld,
    attacker: Option<EntityRef>,
    target: EntityRef,
    result: DamageResult,
) {
    let Some(attacker) = attacker.filter(|_| result.accepted) else {
        return;
    };
    if w.hits.countered.take() == Some(attacker) {
        return;
    }
    if w.we(attacker).buff_on_damage_at_drain().is_none() || w.we(attacker).buff_on_damage_time_at_drain() == 0 {
        return;
    }
    if !result.landed {
        crate::refuse!(
            "{} lands a direct hit with a BuffOnDamage after the battle's end, which is not modelled",
            w.we(attacker).name()
        );
    }
    if let Some(entity) = entity_of(w, target) {
        buff_on_damage(w, attacker, entity);
    }
}

pub fn buff_on_damage(w: &mut BattleWorld, attacker: EntityRef, target: EntityRef) {
    let data = w.we(attacker).data.clone();
    let name = w.we(attacker).buff_on_damage_at_drain().expect("a BuffOnDamage at the drain");
    let buff = w.buff_data(&name);
    // A hit applies its buff with the attacker as its parent, which a stacking buff keeps: its
    // instance would leave with the attacker and bar another from the same parent. No row does.
    if buff.enable_stacking {
        crate::refuse!("{} applies a stacking BuffOnDamage kept with its parent, not modelled", data.name);
    }
    if !world_entity::untouchable(w, target) {
        let time = w.we(attacker).buff_on_damage_time_at_drain();
        let (level, side) = (w.we(attacker).packed_level, w.we(attacker).side());
        buff_component::apply(w, target, buff, time, level, Some(attacker), side);
    }
}

pub fn drain_projectile_buff(
    w: &mut BattleWorld,
    projectile: EntityRef,
    victim: EntityRef,
    result: DamageResult,
) {
    let data = w.proj(projectile).data.clone();
    let Some(target_buff) = data.target_buff.as_deref().filter(|_| result.accepted && !data.apply_buff_before_damage)
    else {
        return;
    };
    if entity_of(w, victim) != Some(victim) {
        return;
    }
    let buff = w.buff_data(target_buff);
    let (level, side) = (w.proj(projectile).packed_level, w.proj(projectile).side);
    let time = data.buff_time(level);
    let (projectile_id, victim_id) = (w.base_id(projectile), w.base_id(victim));
    w.events.projectile_buff(w.tick, projectile_id, &buff, time, &[victim_id]);
    buff_component::apply(w, victim, buff, time, level, Some(projectile), side);
}

pub fn deal_buff_damage_now(w: &mut BattleWorld, due: BuffHitDue) {
    let target = due.target;
    if w.we(target).hit_points.is_none() {
        return;
    }
    let before = hit_points_of_present(w, target);
    // The damage of a buff comes from its source: an area effect, which is never struck back, or a
    // character, whose buff on a reflecting unit is not modelled.
    let source = due.source;
    if w.we(target).data.reflected_attack_buff.is_some() && source.is_some_and(|s| w.as_we(s).is_some()) {
        crate::refuse!(
            "{} reflects and takes a buff's damage from a character, not modelled",
            w.we(target).name()
        );
    }
    let passes_hidden = due.buff.buff.per_hit.as_ref().is_some_and(|p| p.damages_hidden);
    let fixed = due.queued_reduction.map(|percent| (target, percent));
    let result = with_entry_reduction(w, fixed, |w| {
        world_entity::take_damage_over_time(w, target, due.damage, source, passes_hidden)
    });
    refuse_buff_hit_source(w, target, source, result);
    if result.accepted {
        counter::reactions_heard(w, target, source);
    }
    reflect(w, target, source, before, result, 0, 0);
    // The event renders the instance itself as it stands now; the carrier's list holds it while listed.
    let buff = match w.we(target).buffs.items.iter().find(|b| b.key == due.buff_key) {
        Some(live) => values::buff_instance(w, live),
        None => values::buff_instance(w, &due.buff),
    };
    let target_id = w.base_id(target);
    w.events.buff_damaged(w.tick, target_id, buff, due.damage, before, &result);
    // Every object a buff's source can be is a battle entity; with no source, nothing.
    let attacker = source;
    if result.died {
        // The killing side is the one the buff was applied for.
        world_entity::die_by_side(w, target, attacker, due.side);
    } else if result.landed {
        reference_drop(w, attacker, target, false);
    }
}

pub fn refuse_buff_hit_source(
    w: &BattleWorld,
    target: EntityRef,
    source: Option<EntityRef>,
    result: DamageResult,
) {
    if !result.accepted {
        return;
    }
    let mut refused: Option<String> = None;
    if let Some(dealer) = source.and_then(|s| w.as_we(s)) {
        let buffs = &dealer.buffs;
        if buffs.damage_percent() != 100
            || (w.we(target).target_view.crown_tower_target && buffs.crown_tower_damage_percent() != 100)
        {
            refused = Some(format!("{}, whose buffs' damage percents the game scales it by", dealer.name()));
        } else if dealer.buff_on_damage_at_drain().is_some() && dealer.buff_on_damage_time_at_drain() != 0 {
            refused = Some(format!("{}, whose BuffOnDamage the game applies to the carrier after it", dealer.name()));
        }
    } else if let Some(projectile) = source.and_then(|s| w.as_proj(s)) {
        let data = &projectile.data;
        if let Some(shooter) = projectile.owner.and_then(|o| w.as_ch(o)) {
            refused = Some(format!(
                "{}, whose shooter {} the game credits with it",
                projectile.name(),
                shooter.entity.name()
            ));
        } else if let Some(tower) = projectile.owner.and_then(|o| w.as_tower(o)) {
            refused = Some(format!(
                "{}, whose shooter is the tower {}, which the game may credit with it",
                projectile.name(),
                tower.entity.name()
            ));
        } else if data.target_buff.is_some() && !data.apply_buff_before_damage {
            refused = Some(format!("{}, whose TargetBuff the game applies to the carrier after it", projectile.name()));
        }
    }
    if let Some(refused) = refused {
        crate::refuse!("{} takes a buff's damage over time from {}, not modelled", w.we(target).name(), refused);
    }
}

/// A buff's heal tick: dealt now, or queued for the drain (`HitQueue::buff_heals_queued`).
pub fn buff_heal(w: &mut BattleWorld, target: EntityRef, buff: &BuffInstance, heal: i32) {
    if w.hits.buff_heals_queued {
        let due = BuffHealDue { target, buff: buff.clone(), heal };
        w.hits.queued_hits.push(QueuedHit::BuffHeal(due));
    } else {
        deal_buff_heal(w, target, buff, heal);
    }
}

pub fn deal_queued_buff_heal(w: &mut BattleWorld, due: BuffHealDue) {
    if entity_of(w, due.target).is_some() && w.we(due.target).hit_points.is_some() {
        deal_buff_heal(w, due.target, &due.buff, due.heal);
    }
}

/// The caller holds the instance (BuffComponent is taken out for its visit).
pub fn deal_buff_heal(w: &mut BattleWorld, target: EntityRef, buff: &BuffInstance, heal: i32) {
    let before = hit_points_of_present(w, target);
    w.we_mut(target).take_heal(heal, buff.buff.allowed_over_heal_percent);
    let target_id = w.base_id(target);
    let rendered = values::buff_instance(w, buff);
    w.events.buff_healed(w.tick, target_id, rendered, heal, before);
}

pub fn deal_area_effect_damage(
    w: &mut BattleWorld,
    area_effect: EntityRef,
    victim: Option<EntityRef>,
    damage: i32,
) -> DamageResult {
    let Some(victim) = victim.filter(|v| entity_of(w, *v) == Some(*v)) else {
        return DamageResult::NOTHING;
    };
    // The damage entry lets the hit of an area effect that reaches hidden units through while its
    // victim is hidden.
    let before = hit_points_of(w, victim);
    let affects_hidden = w.aoe(area_effect).data.affects_hidden;
    let result =
        world_entity::take_damage_from(w, victim, damage, 0, 0, 0, affects_hidden, None, Some(area_effect));
    reflect(w, victim, Some(area_effect), before, result, 0, 0);
    let (area_id, victim_id) = (w.base_id(area_effect), w.base_id(victim));
    w.events.area_effect_hit(w.tick, area_id, victim_id, damage, &result);
    if result.died {
        world_entity::die(w, victim, Some(area_effect));
    }
    result
}
