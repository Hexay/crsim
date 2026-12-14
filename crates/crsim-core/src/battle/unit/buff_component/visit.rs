//! The visit (step, life condition, source clock,
//! spawner, damage and heal over time, removal), the row statics, entityRemoved, damageReduction
//! and spawnRate.

use crate::battle::expression::{expression_compiler, expression_evaluator};
use crate::battle::refusal::Refusal;
use crate::battle::unit::battle_expression_environment::{
    BattleExpressionEnvironment, BattleExpressionResolver,
};
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::buff_data::{BuffData, PerHit};
use crate::battle::unit::buff_instance::{self, BuffInstance, FOREVER};
use crate::battle::unit::character_spawns;
use crate::battle::unit::hit_queue;
use crate::pathfinding::combat::level_scaling;
use crate::pathfinding::combat::scaling_globals::ScalingGlobals;
use crate::pathfinding::combat::scaling_mode::ScalingMode;
use crate::pathfinding::grid_entities::EntityRef;

use super::apply::{current, removed_event, render};
use super::{PERCENT, STEP_MS, on_removed};

const PROTECTION_CAP: &str = "PROTECTION_CAP_PERCENTAGE";

/// The list index of the instance under `key`.
/// TODO: visit a snapshot of the list, so an instance another removal (a hook's action run at once) takes
/// off the list mid-visit is still stepped, detached; that case refuses for now.
fn listed_at(w: &BattleWorld, me: EntityRef, key: &str) -> usize {
    match w.we(me).buffs.items.iter().position(|i| i.key == key) {
        Some(at) => at,
        None => std::panic::panic_any(Refusal::new(format!(
            "crsim: buff instance {key} left {}'s list during its visit, not modelled",
            w.we(me).name()
        ))),
    }
}

pub fn visit(w: &mut BattleWorld, me: EntityRef) {
    if w.we(me).buffs.items.is_empty() {
        return;
    }
    let snapshot: Vec<String> = w.we(me).buffs.items.iter().map(|i| i.key.clone()).collect();
    let mut removed: Vec<BuffInstance> = Vec::new();
    for key in snapshot.iter().rev() {
        let at = listed_at(w, me, key);
        w.we_mut(me).buffs.items[at].step(STEP_MS);
        ask_life_condition(w, me, key);
        let at = listed_at(w, me, key);
        let mut instance = w.we(me).buffs.items[at].clone();
        follow_source(w, &mut instance);
        w.we_mut(me).buffs.items[at] = instance;
        let rate = spawn_rate(w, me);
        if w.we_mut(me).buffs.items[at].step_spawner(rate) {
            let instance = w.we(me).buffs.items[at].clone();
            character_spawns::buff_spawn(w, me, &instance);
            let at = listed_at(w, me, key);
            w.we_mut(me).buffs.items[at].spawner_fired();
        }
        let at = listed_at(w, me, key);
        let period = w.we_mut(me).buffs.items[at].count_hit(STEP_MS);
        if period != 0 {
            let instance = w.we(me).buffs.items[at].clone();
            over_time(w, me, &instance, period);
        }
        let at = listed_at(w, me, key);
        let (parent, remaining) = (w.we(me).buffs.items[at].parent, w.we(me).buffs.items[at].remaining);
        if buff_instance::finished(w, parent, remaining) {
            let mut instance = w.we_mut(me).buffs.items.remove(at);
            on_removed(w, me, &mut instance);
            removed.push(instance);
        }
    }
    for instance in &removed {
        removed_event(w, me, instance);
    }
}

pub fn ask_life_condition(w: &mut BattleWorld, me: EntityRef, key: &str) {
    let at = listed_at(w, me, key);
    let instance = &w.we(me).buffs.items[at];
    let Some(condition) = instance.buff.alive_if_true.clone() else {
        return;
    };
    if !instance.asks_life_condition() {
        return;
    }
    let expression = match w.we(me).buffs.life_conditions.get(&condition) {
        Some(expression) => expression.clone(),
        None => {
            let resolver = BattleExpressionResolver { context: me, world: w };
            let expression = expression_compiler::compile(&condition, Some(&resolver))
                .unwrap_or_else(|e| panic!("{e}"));
            w.we_mut(me).buffs.life_conditions.insert(condition, expression.clone());
            expression
        }
    };
    let mut environment = BattleExpressionEnvironment { context: me, world: w };
    let answer = expression_evaluator::evaluate(&expression, &mut environment);
    let at = listed_at(w, me, key);
    let listed = w.we(me).buffs.items[at].clone();
    let value = render(w, me, &listed);
    let (tick, id) = (w.tick, w.base_id(me));
    w.events.life_condition_asked(tick, id, value, answer);
    if answer == 0 {
        w.we_mut(me).buffs.items[at].expire();
    }
}

pub fn follow_source(w: &BattleWorld, instance: &mut BuffInstance) {
    let Some(source) = instance.source else {
        return;
    };
    if !instance.buff.hit_tick_from_source || instance.remaining == FOREVER {
        return;
    }
    let Some(area_effect) = w.as_aoe(source) else {
        crate::refuse!(
            "{} follows the clock of a source that is not an area effect, which is not modelled",
            instance.buff.name
        );
    };
    instance.follow_source(area_effect.age(), STEP_MS);
}

pub fn over_time(w: &mut BattleWorld, me: EntityRef, instance: &BuffInstance, period: i32) {
    let buff = &instance.buff;
    let level = instance.packed_level;
    let mut damage;
    let mut heal;
    let entity = w.we(me);
    if let Some(per_hit) = &buff.per_hit {
        (damage, heal) = per_hit_amounts(buff, per_hit, level, entity.view.crown_tower, entity.view.building);
    } else if entity.view.crown_tower {
        damage = crown_tower_damage(buff, level);
        heal = crown_tower_heal(buff, level);
    } else {
        damage = damage_per_second(buff, level) * period / 1000;
        heal = at_level(buff, buff.heal_per_second, level) * period / 1000;
        if entity.view.building && buff.building_damage_percent != 0 {
            damage = buff.building_damage_percent * damage / PERCENT;
        }
    }
    let passes_hidden = buff.per_hit.as_ref().is_some_and(|p| p.damages_hidden);
    let dodged = w.hits.buff_hit_dodged_at_visit
        && (w.as_ch(me).is_some_and(|c| c.dodging_damage())
            || !passes_hidden && crate::battle::unit::world_entity::hidden(w, me));
    if damage >= 1 && !dodged {
        damage = unprotected_reduction(w, me, damage);
        if w.we(me).hit_points.is_some() {
            let current = current(w, me, instance);
            let queued_reduction = hit_queue::pulse_reduction(w, me);
            w.hits.deal_buff_damage(me, &current, damage, queued_reduction);
        }
    }
    if w.as_ch(me).is_some_and(|c| c.kamikaze_hit_ended) {
        heal = 0;
    }
    if heal >= 1 && w.we(me).hit_points.is_some() {
        let current = current(w, me, instance);
        hit_queue::buff_heal(w, me, &current, heal);
    }
}

/// (damage, heal) of one hit of a 17.456 per-hit buff at the packed level.
fn per_hit_amounts(buff: &BuffData, p: &PerHit, level: i32, tower: bool, building: bool) -> (i32, i32) {
    if tower {
        let heal = match p.tower_healing {
            Some(t) => at_level(buff, t, level),
            None if p.heal > 0 => crate::refuse!(
                "{} heals a crown tower without a 17.456 TowerHealing, which is not established",
                buff.name
            ),
            None => 0,
        };
        return (at_level(buff, p.tower_damage, level), heal);
    }
    let mut damage = at_level(buff, p.damage, level);
    if building {
        if let Some(b) = p.building_damage {
            damage = at_level(buff, b, level);
        } else if buff.building_damage_percent != 0 {
            damage = buff.building_damage_percent * damage / PERCENT;
        }
    }
    (damage, at_level(buff, p.heal, level))
}

pub fn crown_tower_heal(buff: &BuffData, packed_level: i32) -> i32 {
    let value = at_level(buff, buff.heal_per_second, packed_level);
    let percent = buff.crown_tower_damage_percent.max(-100) + 100;
    (percent * value + 99) / 100
}

pub fn damage_per_second(buff: &BuffData, packed_level: i32) -> i32 {
    let mut value = at_level(buff, buff.damage_per_second, packed_level);
    let frequency = buff.hit_frequency;
    if (1..=1000).contains(&frequency) {
        let step = 1000 / (frequency & 0xffff);
        value = value / step * step;
    }
    value
}

pub fn crown_tower_damage(buff: &BuffData, packed_level: i32) -> i32 {
    if buff.crown_tower_damage_per_hit >= 1 {
        return at_level(buff, buff.crown_tower_damage_per_hit, packed_level);
    }
    let mut value = damage_per_second(buff, packed_level);
    let percent = buff.crown_tower_damage_percent.max(-100) + 100;
    value = (percent * value + 99) / 100;
    value * buff.hit_frequency.max(0) / 1000
}

pub fn at_level(buff: &BuffData, value: i32, packed_level: i32) -> i32 {
    level_scaling::scale(
        &ScalingGlobals::standard(),
        value,
        packed_level,
        ScalingMode::CardDamage,
        Some(&buff.rarity),
    )
}

pub fn entity_removed(w: &mut BattleWorld, me: EntityRef, removed: EntityRef) {
    let mut i = w.we(me).buffs.items.len();
    while i > 0 {
        i -= 1;
        let instance = &w.we(me).buffs.items[i];
        if instance.parent == Some(removed) {
            let mut instance = w.we_mut(me).buffs.items.remove(i);
            on_removed(w, me, &mut instance);
            removed_event(w, me, &instance);
        } else if instance.source == Some(removed) {
            w.we_mut(me).buffs.items[i].forget_source();
        }
    }
}

/// Native-derived: `damage_reduction` where damage is queued: an area effect's damage, a damage buff's
/// tick or a damage-taking action's hit. Client 17.456 reduces such damage once, at entry
/// (`damage_application::entry_reduction`), so the queue-side reduction is skipped.
pub fn unprotected_reduction(w: &BattleWorld, me: EntityRef, amount: i32) -> i32 {
    if w.hits.reduces_once_at_entry {
        return amount;
    }
    damage_reduction(w, me, amount)
}

pub fn damage_reduction(w: &BattleWorld, me: EntityRef, amount: i32) -> i32 {
    reduce_by(amount, reduction_percent(w, me))
}

pub fn reduce_by(amount: i32, percent: i32) -> i32 {
    if percent == 0 {
        return amount;
    }
    (PERCENT - percent) * amount / PERCENT
}

/// The entity's DamageReduction percent now: the highest and lowest buff values summed, capped.
pub fn reduction_percent(w: &BattleWorld, me: EntityRef) -> i32 {
    let mut high = 0;
    let mut low = 0;
    for instance in &w.we(me).buffs.items {
        let value = instance.buff.damage_reduction;
        high = high.max(value);
        low = low.min(value);
    }
    let total = high + low;
    if total == 0 {
        return 0;
    }
    // `&BattleWorld` reads the cached global or the records (same answer).
    let cap = match w.global_numbers.get(PROTECTION_CAP) {
        Some(&cap) => cap,
        None => crate::battle::unit::world_entity::thrown(w.records().global_number(PROTECTION_CAP)),
    };
    total.min(cap).max(-cap)
}

pub fn spawn_rate(w: &BattleWorld, me: EntityRef) -> i32 {
    let entity = w.we(me);
    if (entity.view.flags & entity.view.flag_bits.no_spawn_timer()) != 0 {
        return 0;
    }
    entity.buffs.spawn_rate_of_rows()
}
