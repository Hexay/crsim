//! A travelling projectile's hit (split from projectile.rs).

use crate::battle::data::client_17_456;
use crate::battle::projectile::projectile_entity;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_entity;
use crate::battle::unit::character_spawns;
use crate::battle::unit::world_entity;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state::{DASHING, JUMPING};

use super::{queued_kill, QueuedHit, TravellingHitDue};

/// `ContactRule.collidesInAnyState(view)` over the battle: the arena does not implement
/// `GridEntities`, so the building clause asks the installed query (CharacterEntity:656) here.
fn collides_in_any_state(w: &mut BattleWorld, entity: EntityRef) -> i32 {
    let view = &w.we(entity).view;
    if (view.flags & view.flag_bits.no_check_collisions()) != 0 {
        return 0;
    }
    // libg 0x12a8ca0: an attached rider is a candidate only for a projectile (kind 4) with AttachedCanTakeDamage.
    if view.attached
        && !(w.we(entity).data.attached_can_take_damage
            && w.records.as_ref().is_some_and(|r| client_17_456::plays(r.tables().version())))
    {
        return 0;
    }
    let view = &w.we(entity).view;
    let asks = view.beside_building_query;
    if asks && w.we(entity).data.character_building && character_spawns::beside_another_building(w, entity) {
        0
    } else {
        1
    }
}

pub fn travelling_hit(
    w: &mut BattleWorld,
    projectile: EntityRef,
    entity: EntityRef,
    x: i32,
    y: i32,
    hit_id: i32,
) -> bool {
    let data = w.proj(projectile).data.clone();
    crate::trace!(w, "Projectile_travellingHit", w.base_id(projectile), w.base_id(entity), x, y);
    let runs_on_hit = w.records.as_ref().is_some_and(|r| client_17_456::plays(r.tables().version()));
    if !runs_on_hit && let Some(action) = &data.on_hit_target_action {
        crate::refuse!(
            "{} is a flying body with the OnHitTargetAction {}, which its hits on its way would run, not modelled",
            data.name,
            action
        );
    }
    if data.only_enemies && (w.we(entity).side() & 1) == (w.proj(projectile).side & 1) {
        return false;
    }
    let id = w.base_id(entity);
    if w.proj(projectile).hit_ids.contains(&id) {
        return false;
    }
    // Gotcha: a 2v2 king pair is one target; a body that hit one king passes the other.
    if let Some(mate) = w.pool_mate(entity)
        && w.proj(projectile).hit_ids.contains(&w.base_id(mate))
    {
        return false;
    }
    // An entity its volley's group has doomed is passed over, and not listed as hit.
    if let Some(group) = w.proj(projectile).group
        && w.projectile_groups[group.0 as usize].dooms(id)
    {
        return false;
    }
    let is_character = w.as_ch(entity).is_some();
    if is_character && collides_in_any_state(w, entity) == 0 {
        return false;
    }
    if is_character
        && w.we(entity).view.state == DASHING
        && w.we(entity).data.dash_immune_to_damage_time_ms > 0
    {
        return false;
    }
    // A character tunnelling to its placement is not spared here: the hit is queued for it, and the
    // damage entry refuses it at the drain, but a projectile that stops at collisions stops at it.
    if world_entity::untouchable(w, entity) && !(is_character && character_entity::tunnelling(w, entity)) {
        w.proj_mut(projectile).hit_ids.push(id);
        return false;
    }
    let (state, air) = (w.we(entity).view.state, w.we(entity).view.air);
    if !data.aoe_to_air && air {
        return false;
    }
    if !data.aoe_to_ground && !air {
        return false;
    }
    if !data.aoe_to_air && state == JUMPING {
        return false;
    }
    if !data.aoe_to_air && state == DASHING && w.we(entity).data.jump_height >= 1 {
        return false;
    }
    if w.we(entity).hit_points.is_none() {
        return false;
    }
    let crown_tower = w.we(entity).view.crown_tower;
    // The travelling hit reads no deflection: the row's amounts at the level.
    let mut damage = if crown_tower {
        w.proj(projectile).undeflected_tower_damage()
    } else {
        w.proj(projectile).undeflected_damage()
    };
    if projectile_entity::has_action_holder(w, projectile) {
        damage = projectile_entity::listened_damage(w, projectile, damage, hit_id, crown_tower, Some(entity));
    }
    let standing = super::reflect::hit_points_of_present(w, entity) >= 1;
    w.proj_mut(projectile).hit_ids.push(id);
    // A carrier whose row attaches its riders has their ids listed with its own, so they are never
    // hit apart.
    if is_character && w.we(entity).data.spawn_attach {
        let riders = w.ch(entity).riders.clone();
        for rider in riders {
            if w.we(rider).data.attached_can_take_damage {
                continue;
            }
            let rider_id = w.base_id(rider);
            w.proj_mut(projectile).hit_ids.push(rider_id);
        }
    }
    let (view_x, view_y) = (w.we(entity).view.x, w.we(entity).view.y);
    w.hits.queued_hits.push(QueuedHit::Travelling(TravellingHitDue {
        projectile,
        target: entity,
        damage,
        hit_id,
        direction_x: view_x - x,
        direction_y: view_y - y,
        deflection: false,
    }));
    if let Some(group) = w.proj(projectile).group
        && queued_kill(w, entity)
    {
        w.projectile_groups[group.0 as usize].doom(id);
    }
    // libg travelling hit 0x12b5ef8: after the queue and the doom, on a target standing before it, once per id.
    if data.on_hit_target_action.is_some() && standing && !w.proj(projectile).on_hit_ids.contains(&id) {
        w.on_hit_target(projectile, entity);
        w.proj_mut(projectile).on_hit_ids.push(id);
    }
    if data.pushback >= 1 && is_character {
        let (px, py) = (w.proj(projectile).x, w.proj(projectile).y);
        character_entity::pushed_by_travelling_hit(w, entity, px, py, data.pushback, data.pushback_all);
    }
    // A projectile that stops at collisions is finished by a hit on an entity that had hit points
    // left: any, as the hit waits for the drain, whose guards are not asked yet.
    if standing && data.check_collisions {
        projectile_entity::finish_on_collision(w, projectile);
        return true;
    }
    false
}
