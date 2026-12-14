//! How a landed hit of a unit without a projectile reaches its target: the two damages, the hit id,
//! the direction, the area in place of the target and the owner's recoil.

use super::hit_queries::HitQueries;
use super::targeting_state::TargetingState;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::math::fixed_math;

pub fn resolve(
    t: &TargetingState,
    target: Option<EntityRef>,
    mut damage: i32,
    missed: bool,
    queries: &mut impl HitQueries,
) {
    let cfg = &t.config;
    let mut crown_tower_damage = crown_tower_damage(cfg.crown_tower_damage_percent, damage);
    // Read before the hit id is counted and the damage dealt.
    let owner_moves = queries.owner_movement_on();
    let hit_id = queries.next_hit_id();
    if queries.hit_listeners() && !missed {
        damage = queries.listened_damage(damage, hit_id, false);
        crown_tower_damage = queries.listened_damage(crown_tower_damage, hit_id, true);
    }
    if cfg.area_damage_radius >= 1 && !missed {
        let x = if cfg.self_as_aoe_center {
            queries.grid(t.owner).x
        } else {
            t.last_reference_x
        };
        let y = if cfg.self_as_aoe_center {
            queries.grid(t.owner).y
        } else {
            t.last_reference_y
        };
        queries.area_damage(
            t,
            x,
            y,
            cfg.area_damage_radius,
            damage,
            crown_tower_damage,
            hit_id,
        );
        queries.step_pushback(None);
        return;
    }
    let Some(target) = target else {
        return;
    };
    if missed {
        return;
    }
    let direction_x = t.last_reference_x - queries.grid(t.owner).x;
    let direction_y = t.last_reference_y - queries.grid(t.owner).y;
    queries.step_pushback(Some(target));
    let dealt = if queries.view(target).crown_tower_target {
        crown_tower_damage
    } else {
        damage
    };
    queries.deal_damage(target, dealt, hit_id, direction_x, direction_y);
    queries.direct_hit_dealt();
    if owner_moves {
        queries.attack_recoil(t.last_reference_x, t.last_reference_y);
    }
}

pub fn crown_tower_damage(percent: i32, damage: i32) -> i32 {
    let scale = percent.max(-100) + 100;
    fixed_math::div_or_zero(scale * damage + 99, 100)
}
