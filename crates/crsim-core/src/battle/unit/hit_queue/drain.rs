//! The drain (`drainTypedHits`), an action's damage at the drain,
//! the typed hits' pipeline and refusals (an area effect's hits are in area_hits.rs).

use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::buff_component;
use crate::battle::unit::world_entity;
use crate::pathfinding::combat::level_scaling;
use crate::pathfinding::combat::rarity_table::RarityTable;
use crate::pathfinding::combat::scaling_globals::ScalingGlobals;
use crate::pathfinding::combat::scaling_mode::ScalingMode;
use crate::pathfinding::grid_entities::EntityRef;

use super::area_hits::with_entry_reduction;
use super::{
    circle_kill_now, clearing_kill_now, deal_queued_buff_heal, deal_area_damage_now, drain_area_damage, drain_area_typed_hit, deal_buff_damage_now, deal_damage_for_side,
    deal_damage_full, deal_damage_passing, deal_projectile_damage, drain_buff_on_damage, drain_projectile_buff,
    hit_points_of, kamikaze_drain_now, kamikaze_kill_now, kill_now, reflect, reflected_hit_now, takes_no_damage,
    tether_hit_now, type_action, ActionDamageDue, QueuedHit, TypedHit,
};

/// Gotcha: the loop re-reads the queue's length after every hit (a reflect queues during it);
/// index the queue afresh each step, never iterate a borrowed slice.
pub fn drain_typed_hits(w: &mut BattleWorld) {
    w.hits.drained_tick = Some(w.tick);
    super::doom_carry_at_drain(w);
    w.hits.queued_total_starts.clear();
    if w.hits.heals_drain_first {
        let (heals, hits): (Vec<_>, Vec<_>) =
            w.hits.queued_hits.drain(..).partition(QueuedHit::is_heal);
        w.hits.queued_hits = heals.into_iter().chain(hits).collect();
    }
    let mut index = 0;
    while index < w.hits.queued_hits.len() {
        let queued = w.hits.queued_hits[index].clone();
        index += 1;
        let hit = match queued {
            QueuedHit::Reflected(reflected) => {
                reflected_hit_now(w, reflected);
                continue;
            }
            QueuedHit::Direct(d) => {
                w.hits.countered = None;
                let result = deal_damage_for_side(
                    w,
                    d.attacker,
                    d.target,
                    d.damage,
                    d.direction_x,
                    d.direction_y,
                    false,
                    d.side,
                );
                drain_buff_on_damage(w, d.attacker, d.target, result);
                continue;
            }
            QueuedHit::Area(a) => {
                deal_area_damage_now(w, a.attacker, a.victim, a.damage, a.hit_id);
                continue;
            }
            QueuedHit::Tether(t) => {
                tether_hit_now(w, t.owner, t.victim, t.damage, t.direction_x, t.direction_y);
                continue;
            }
            QueuedHit::CarriedPush(p) => {
                deal_damage_full(w, p.attacker, p.target, p.damage, p.direction_x, p.direction_y, true, -1, p.no_counter);
                continue;
            }
            QueuedHit::ProjectileArea(s) => {
                let result = deal_projectile_damage(w, s.projectile, s.victim, s.damage, s.hit_id, 0, 0);
                drain_projectile_buff(w, s.projectile, s.victim, result);
                continue;
            }
            QueuedHit::Projectile(h) => {
                let result =
                    deal_projectile_damage(w, h.projectile, h.target, h.damage, h.hit_id, h.direction_x, h.direction_y);
                drain_projectile_buff(w, h.projectile, h.target, result);
                continue;
            }
            QueuedHit::Travelling(h) => {
                let result =
                    deal_projectile_damage(w, h.projectile, h.target, h.damage, h.hit_id, h.direction_x, h.direction_y);
                if h.deflection {
                    drain_projectile_buff(w, h.projectile, h.target, result);
                }
                continue;
            }
            QueuedHit::ActionDamage(due) => {
                drain_action_damage(w, due);
                continue;
            }
            QueuedHit::Buff(due) => {
                deal_buff_damage_now(w, due);
                continue;
            }
            QueuedHit::Capture(c) => {
                deal_damage_passing(w, Some(c.owner), c.unit, c.damage, 0, 0, true);
                continue;
            }
            QueuedHit::CircleKill(k) => {
                circle_kill_now(w, k.target, k.radius, k.amount);
                continue;
            }
            QueuedHit::KamikazeKill(k) => {
                kamikaze_kill_now(w, k.unit, k.amount);
                continue;
            }
            QueuedHit::KamikazeDrain(d) => {
                kamikaze_drain_now(w, d.unit, d.damage);
                continue;
            }
            QueuedHit::ActionKill(k) => {
                kill_now(w, k.target, k.killer, k.amount);
                continue;
            }
            QueuedHit::ClearingKill(k) => {
                clearing_kill_now(w, k.target, k.amount);
                continue;
            }
            QueuedHit::ActionHeal(h) => {
                if let Some(hp) = crate::battle::action::action_owner::action_hit_points_mut(w, h.owner) {
                    crate::pathfinding::combat::healing::heal(hp, h.amount, h.max_over_heal_percent, h.king_tower);
                }
                continue;
            }
            QueuedHit::BuffHeal(h) => {
                deal_queued_buff_heal(w, h);
                continue;
            }
            QueuedHit::Typed(hit) => hit,
        };
        drain_typed_hit(w, hit);
    }
    w.hits.queued_hits.clear();
    w.hits.queued_total_starts.clear();
}

/// The typed hit's branch of `drainTypedHits` (:1554-1599).
fn drain_typed_hit(w: &mut BattleWorld, hit: TypedHit) {
    let target = hit.target;
    if w.we(target).hit_points.is_none() {
        return;
    }
    if hit.area_damage.is_some() {
        drain_area_damage(w, hit);
        return;
    }
    if hit.area_source.is_some() {
        drain_area_typed_hit(w, hit);
        return;
    }
    let kind = hit.kind.clone().expect("a typed hit's type");
    let amount = pipeline(w, &hit);
    crate::trace!(w, "HitQueue_drain", w.base_id(target), hit.source.map(|s| w.base_id(s)), amount);
    let damage_id = if kind.acquire_damage_id { w.next_hit_id() } else { 0 };
    // A source that has left the battle kills as nothing does.
    let source = hit.source.filter(|s| !w.we(*s).left);
    let result = world_entity::take_typed_hit(w, target, source, amount, damage_id, hit.direction_x, hit.direction_y);
    // The death runs inside the hit, before the type's actions are scheduled.
    if result.died {
        world_entity::die(w, target, source);
    }
    // No reference holds a typed hit from a source with a BuffOnDamage, which the game applies at the drain.
    if let Some(s) = source.filter(|s| result.accepted && w.we(*s).data.may_buff_on_damage()) {
        crate::refuse!("{} deals a typed hit with a BuffOnDamage, not modelled", w.we(s).name());
    }
    if let (Some(s), Some(action)) = (hit.source, kind.action_on_source) {
        let holder = world_entity::action_holder(w, s);
        let instigator = world_entity::action_holder(w, target);
        action_holder::schedule_caused(w, holder, type_action(hit.tree, &kind, action), OWN_DELAY, false, Some(instigator));
    }
    if let Some(action) = kind.action_on_target {
        let holder = world_entity::action_holder(w, target);
        let instigator = hit.source.map(|s| world_entity::action_holder(w, s));
        action_holder::schedule_caused(w, holder, type_action(hit.tree, &kind, action), OWN_DELAY, false, instigator);
    }
    let source_id = source.map(|s| w.base_id(s));
    let target_id = w.base_id(target);
    w.events.typed_hit_dealt(w.tick, source_id, target_id, amount, damage_id, &result);
}

pub fn drain_action_damage(w: &mut BattleWorld, due: ActionDamageDue) {
    let target = due.target;
    if w.we(target).hit_points.is_none() {
        return;
    }
    let source = due.source.filter(|s| !w.we(*s).left);
    let area_source = due.area_source.filter(|a| w.live_object(w.base_id(*a)) == Some(*a));
    let projectile_source = due.projectile_source.filter(|p| w.live_object(w.base_id(*p)) == Some(*p));
    let damage = &due.damage;
    let mut amount = 0;
    if !takes_no_damage(w, target) {
        amount = damage.amount(w.we(target).target_view.crown_tower_target) + due.added;
        // A source that has left is none of the three here: a scaled hit with an
        // amount from a character, or an area effect while hits are not held, stays refused.
        if damage.level_scaled
            && amount != 0
            && ((source.is_none() && due.source.is_some())
                || (area_source.is_none() && due.area_source.is_some() && !w.hits_held))
        {
            crate::refuse!(
                "a damage-taking action's hit of an amount scaled by the level of a character or area effect source no longer in the battle is not modelled"
            );
        }
        let globals = ScalingGlobals::standard();
        if let Some(s) = source.filter(|_| damage.level_scaled) {
            let e = w.we(s);
            amount = level_scaling::scale(&globals, amount, e.packed_level, ScalingMode::CardDamage, Some(&e.data.rarity));
        } else if let Some(a) = area_source.filter(|_| damage.level_scaled) {
            let e = w.aoe(a);
            amount = level_scaling::scale(&globals, amount, e.packed_level, ScalingMode::CardDamage, Some(&e.data.rarity));
        } else if let Some(p) = projectile_source.filter(|_| damage.level_scaled) {
            // A projectile's own row and level; it carries no buffs, so no percentages follow.
            let e = w.proj(p);
            amount = level_scaling::scale(&globals, amount, e.packed_level, ScalingMode::CardDamage, Some(&e.data.rarity));
        }
        if let Some(s) = source.filter(|_| !damage.no_amplification && !w.hits.action_hit_percents_at_deal) {
            refuse_typed_percents(w, s, "a damage-taking action's hit");
            amount = amount.max(0);
        }
        if !damage.no_protection {
            amount = buff_component::unprotected_reduction(w, target, amount).max(0);
        }
    }
    let before = hit_points_of(w, target);
    // The hit's cause: the area effect, the projectile or the character, building or tower.
    let cause = area_source.or(projectile_source).or(source);
    let (reflected, damages_hidden) = (damage.reflected, damage.damages_hidden);
    let result = with_entry_reduction(w, due.queued_reduction.map(|percent| (target, percent)), |w| {
        world_entity::take_action_damage(
            w,
            target,
            source,
            cause,
            amount,
            reflected,
            damages_hidden,
            due.direction_x,
            due.direction_y,
        )
    });
    // The action's cause is the hit's attacker: a reflecting target strikes back at a character,
    // building or tower that caused it, as at any hit, and at nothing for an area effect's.
    let attacker = area_source.or(projectile_source).or(source);
    reflect(w, target, attacker, before, result, due.direction_x, due.direction_y);
    if result.died {
        world_entity::die(w, target, attacker);
    }
    if let Some(s) = source.filter(|s| result.accepted && w.we(*s).data.may_buff_on_damage()) {
        crate::refuse!("{} deals a damage-taking action's hit with a BuffOnDamage, not modelled", w.we(s).name());
    }
    let source_id = source.map(|s| w.base_id(s));
    let target_id = w.base_id(target);
    w.events.typed_hit_dealt(w.tick, source_id, target_id, amount, 0, &result);
}

pub fn pipeline(w: &BattleWorld, hit: &TypedHit) -> i32 {
    let kind = hit.kind.as_ref().expect("a typed hit's type");
    let target = hit.target;
    let no_damage = takes_no_damage(w, target);
    let protection = |w: &BattleWorld, a| buff_component::damage_reduction(w, target, a);
    let Some(source) = hit.source else {
        if kind.enable_level_scaling {
            crate::refuse!(
                "the level of a typed hit without a source is not established; {} asks for it",
                kind.name
            );
        }
        return kind.pipeline_protected(hit.amount, no_damage, false, None, 0, |a| protection(w, a));
    };
    let present = !w.we(source).left;
    if present && kind.enable_damage_multiplier {
        refuse_typed_percents(w, source, "a typed hit");
    }
    let rarity = if present { w.we(source).data.rarity } else { RarityTable::COMMON };
    let level = w.we(source).packed_level;
    kind.pipeline_protected(hit.amount, no_damage, present, Some(&rarity), level, |a| protection(w, a))
}

pub fn refuse_typed_percents(w: &BattleWorld, source: EntityRef, hit: &str) {
    let buffs = &w.we(source).buffs;
    if buffs.damage_percent() != 100 || buffs.crown_tower_damage_percent() != 100 {
        crate::refuse!("{} from {}, whose buffs scale its damage, is not modelled", hit, w.we(source).name());
    }
}
