//! A projectile's hit on its target, a tether's hit, the reference
//! drop of a landed hit and the queued-kill test. A travelling projectile's hit is travelling.rs's.

use crate::battle::projectile::projectile_entity;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_entity::{self, TARGETING_SLOT};
use crate::battle::unit::world_entity;
use crate::pathfinding::combat::damage_result::DamageResult;
use crate::pathfinding::grid_entities::EntityRef;

use super::{entity_of, hit_points_of, reflect, HitQueue, ProjectileHitDue, QueuedHit, TetherHitDue};

impl HitQueue {
    pub fn deal_projectile_hit(
        &mut self,
        projectile: EntityRef,
        target: EntityRef,
        damage: i32,
        hit_id: i32,
        direction_x: i32,
        direction_y: i32,
    ) {
        self.queued_hits.push(QueuedHit::Projectile(ProjectileHitDue {
            projectile,
            target,
            damage,
            hit_id,
            direction_x,
            direction_y,
        }));
    }

    pub fn tether_hit(
        &mut self,
        owner: EntityRef,
        victim: EntityRef,
        damage: i32,
        direction_x: i32,
        direction_y: i32,
    ) {
        self.queued_hits.push(QueuedHit::Tether(TetherHitDue {
            owner,
            victim,
            damage,
            direction_x,
            direction_y,
        }));
    }
}

/// Gotcha: pass the projectile's hit-heard callback into the damage take only when the
/// projectile has an action holder.
pub fn deal_projectile_damage(
    w: &mut BattleWorld,
    projectile: EntityRef,
    target: EntityRef,
    damage: i32,
    hit_id: i32,
    direction_x: i32,
    direction_y: i32,
) -> DamageResult {
    if entity_of(w, target) != Some(target) {
        return DamageResult::NOTHING;
    }
    let before = hit_points_of(w, target);
    let (group_id, owner) = (w.proj(projectile).group_id, w.proj(projectile).owner);
    let result = if projectile_entity::has_action_holder(w, projectile) {
        let mut heard = |w: &mut BattleWorld| projectile_entity::hit_heard(w, projectile, hit_id, target);
        world_entity::take_damage_heard(
            w,
            target,
            damage,
            group_id,
            direction_x,
            direction_y,
            false,
            owner,
            Some(projectile),
            Some(&mut heard),
        )
    } else {
        world_entity::take_damage_heard(
            w,
            target,
            damage,
            group_id,
            direction_x,
            direction_y,
            false,
            owner,
            Some(projectile),
            None,
        )
    };
    reflect(w, target, Some(projectile), before, result, direction_x, direction_y);
    let (projectile_id, target_id) = (w.base_id(projectile), w.base_id(target));
    w.events.projectile_impacted(w.tick, projectile_id, target_id, damage, &result);
    if result.died {
        world_entity::die(w, target, Some(projectile));
    } else if result.landed {
        reference_drop(w, Some(projectile), target, false);
    }
    result
}

pub fn tether_hit_now(
    w: &mut BattleWorld,
    owner: EntityRef,
    victim: EntityRef,
    damage: i32,
    direction_x: i32,
    direction_y: i32,
) {
    let before = hit_points_of(w, victim);
    let result =
        world_entity::take_damage_from(w, victim, damage, 0, direction_x, direction_y, true, None, Some(owner));
    reflect(w, victim, Some(owner), before, result, direction_x, direction_y);
    let (owner_id, victim_id) = (w.base_id(owner), w.base_id(victim));
    w.events.tether_hit(w.tick, owner_id, victim_id, damage, direction_x, direction_y, &result);
    if result.died {
        world_entity::die(w, victim, Some(owner));
    }
}

pub fn reference_drop(w: &mut BattleWorld, attacker: Option<EntityRef>, hit: EntityRef, kills: bool) {
    // A hit that lands without killing leaves the target below 1 hit point only when it was there
    // already: the subtraction takes nothing from such a target and skips the attacker's hook.
    if !kills && hit_points_of(w, hit) < 1 {
        return;
    }
    let via = attacker.filter(|a| w.as_proj(*a).is_some());
    let shooter = match via {
        Some(projectile) => w.proj(projectile).owner,
        None => attacker,
    };
    let Some(unit) = shooter.filter(|s| w.as_ch(*s).is_some()) else {
        return;
    };
    let data = w.we(unit).data.clone();
    if data.ignore_targets_with_buff.is_none() || !data.deprioritize_targets_with_buff {
        return;
    }
    let active = w.we(unit).base.is_active(TARGETING_SLOT);
    let dropped = if active { character_entity::drop_reference_on_hit(w, unit) } else { None };
    let unit_id = w.base_id(unit);
    let hit_id = w.base_id(hit);
    let via_id = via.map(|v| w.base_id(v));
    let dropped_id = dropped.map(|d| w.base_id(d));
    w.events.reference_dropped_on_hit(w.tick, unit_id, hit_id, via_id, kills, active, dropped_id);
}
