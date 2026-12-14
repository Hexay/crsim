//! A projectile's step: homing, hooks, sweeps, arrival and impact.
//! This part: arrival, the impact and its area and single hits.

use super::{AskerViews, hook};
use crate::battle::projectile::projectile_entity as pe;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_spawns;
use crate::battle::unit::projectile_deflection;
use crate::battle::unit::world_entity;
use crate::pathfinding::combat::area_damage::{self, Area, Chain, Queries as AreaQueries};
use crate::pathfinding::combat::damage_result::DamageResult;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::target::validator_queries::StandardValidatorQueries;

pub fn arrive(w: &mut BattleWorld, p: EntityRef, hookable: bool) {
    if projectile_deflection::arrival_pass(w, p) {
        return;
    }
    let data = w.proj(p).data.clone();
    if data.check_collisions {
        pe::release(w, p);
        return;
    }
    if data.homing && w.proj(p).target.is_some() {
        pe::hand_back_pending(w, p);
    }
    if data.drag_back_speed >= 1 && hookable {
        if w.proj(p).hooked || w.proj(p).target.is_none() {
            pe::release(w, p);
            impact(w, p);
        } else {
            // libg 0x12b664c keeps no held-in-flight state: a hook free on arrival hooks (17.456)
            if w.proj(p).target_held_in_flight
                && !crate::battle::data::client_17_456::plays(w.records().tables().version())
            {
                w.refuse_hook_after_lock(p);
            }
            hook(w, p);
        }
        return;
    }
    pe::release(w, p);
    if w.proj(p).pingpong_time_ms < 1 {
        let pr = w.proj_mut(p);
        pr.move_to(pr.aim_x, pr.aim_y, data.constant_height.max(0));
    } else {
        let pr = w.proj_mut(p);
        pr.move_to(pr.start_x, pr.start_y, 0);
        if let Some(owner) = w.proj(p).owner {
            world_entity::pingpong_returned(w, owner, p);
        }
    }
    impact(w, p);
}

pub fn impact(w: &mut BattleWorld, p: EntityRef) {
    let data = w.proj(p).data.clone();
    let hit_id = w.next_hit_id();
    let base_damage = pe::damage(w, p);
    let target = w.proj(p).target;
    let damage = pe::listened_damage(w, p, base_damage, hit_id, false, target);
    let base_tower_damage = pe::tower_damage(w, p);
    let target = w.proj(p).target;
    let tower_damage = pe::listened_damage(w, p, base_tower_damage, hit_id, true, target);
    refuse_box_area(w, p, damage, tower_damage);
    let pr = w.proj(p);
    let chain = pr.chain;
    let on_ring = chain.is_some_and(|c| w.projectile_chains[c.0 as usize].ring_points)
        && pr.deflections == 0;
    let px = if on_ring { pr.ring_x } else { pr.aim_x };
    let py = if on_ring { pr.ring_y } else { pr.aim_y };
    if data.on_hit_target_action.is_some()
        && let Some(target) = w.proj(p).target
    {
        w.on_hit_target(p, target);
    }
    let buff_first = data.apply_buff_before_damage && data.target_buff.is_some();
    if data.radius >= 1 {
        if buff_first {
            refuse_grouped_area_buff(w, p);
            w.projectile_area_buff(p, px, py);
        }
        area_impact(w, p, px, py, damage, tower_damage, hit_id);
    } else if let Some(target) = w.proj(p).target {
        if buff_first {
            w.projectile_target_buff(p, target);
        }
        single_impact(w, p, target, damage, tower_damage, hit_id);
    }
    if data.homing_like() {
        let (x, y) = (w.proj(p).x, w.proj(p).y);
        w.cell_pass(p, x, y, 0);
    }
    if data.spawn_character_count >= 1 {
        character_spawns::impact_spawn(w, p, px, py);
    }
    if data.spawn_area_effect_object.is_some() && !data.flight_area_effect {
        w.impact_area_effect(p, px, py);
    }
    if (data.spawn_projectile.is_some() || w.proj(p).chain_projectile.is_some()) && w.proj(p).spawn_chain >= 1 {
        w.impact_projectile(p);
    }
    if data.chained_hit_radius >= 1 && w.proj(p).chained_hits < data.chained_hit_count {
        let next = w.chain_target(p);
        if let Some(next) = next {
            pe::hop(w, p, next);
        }
    }
}

pub fn refuse_box_area(w: &mut BattleWorld, p: EntityRef, damage: i32, tower_damage: i32) {
    let data = &w.proj(p).data;
    if data.radius_y < 1 {
        return;
    }
    if damage >= 1
        || tower_damage >= 1
        || data.pushback >= 1
        || data.target_buff.is_some()
        || data.spawn_area_effect_object.is_some()
    {
        crate::refuse!(
            "{} has a RadiusY, which makes its impact's area a box, and its impact deals damage, \
             pushes, applies a buff or makes an area effect, which is not modelled",
            data.name
        );
    }
}

pub fn refuse_grouped_area_buff(w: &mut BattleWorld, p: EntityRef) {
    let pr = w.proj(p);
    if pr.chain.is_none() && !pr.is_grouped() {
        return;
    }
    let data = &pr.data;
    crate::refuse!(
        "{} is a projectile of a group whose impact applies its TargetBuff {} before its damage \
         on its Radius; the game bounds that buff by the group's circle and lists the objects it \
         reached for the whole group, which is not modelled",
        data.name,
        data.target_buff.as_deref().unwrap_or("null")
    );
}

pub fn area_impact(
    w: &mut BattleWorld,
    p: EntityRef,
    px: i32,
    py: i32,
    damage: i32,
    tower_damage: i32,
    hit_id: i32,
) {
    let data = w.proj(p).data.clone();
    if data.homing_like() {
        if data.pingpong_visual_time_ms < 1 {
            let (ax, ay) = (w.proj(p).aim_x, w.proj(p).aim_y);
            w.cell_pass(p, ax, ay, 0);
        }
        return;
    }
    if damage <= 0 && !(data.pushback > 0 && data.always_apply_pushback) {
        return;
    }
    let entities = w.present();
    let area = Area {
        push: data.pushback,
        push_x: px,
        push_y: py,
        ..Area::new(
            px,
            py,
            data.radius,
            damage,
            tower_damage,
            hit_id,
            0,
            !data.only_enemies,
            data.aoe_to_air,
            data.aoe_to_ground,
            false,
        )
    };
    // The chain's list is shared with the area; it is taken out and put back around the call.
    let chain_ref = w.proj(p).chain;
    let mut shared = chain_ref.map(|c| {
        let deflected = w.proj(p).deflections != 0;
        let chain = &mut w.projectile_chains[c.0 as usize];
        let hit_ids = std::mem::take(&mut chain.hit_ids);
        if deflected {
            Chain { x: 0, y: 0, radius: 0, hit_ids }
        } else {
            Chain { x: chain.x, y: chain.y, radius: chain.radius, hit_ids }
        }
    });
    let owner = pe::area_owner(w, p);
    let view = pe::area_owner_view(w, p);
    let outcome = {
        let mut views = AskerViews::new(w, p, view);
        area_damage::damage_chained(
            &mut views,
            &owner,
            &entities,
            &area,
            shared.as_mut(),
            &StandardValidatorQueries,
            &mut ProjectileAreaQueries { p },
        )
    };
    if let (Some(c), Some(shared)) = (chain_ref, shared) {
        w.projectile_chains[c.0 as usize].hit_ids = shared.hit_ids;
    }
    w.projectile_area_damaged(p, &area, &outcome);
}

/// The anonymous AreaDamage.Queries of `areaImpact` (:675).
pub struct ProjectileAreaQueries {
    pub p: EntityRef,
}

impl<'a, 'p> AreaQueries<AskerViews<'a, 'p>> for ProjectileAreaQueries {
    fn untouchable(&self, w: &AskerViews<'a, 'p>, victim: EntityRef) -> bool {
        world_entity::passed_by_area_collection(w.inner.w, victim)
    }

    fn damage(&mut self, w: &mut AskerViews<'a, 'p>, victim: EntityRef, dealt: i32, id: i32) -> DamageResult {
        w.w().hits.deal_projectile_area_damage(self.p, victim, dealt, id)
    }

    fn push(&mut self, w: &mut AskerViews<'a, 'p>, victim: EntityRef, from_x: i32, from_y: i32, distance: i32) -> bool {
        w.w().push_by_area(victim, from_x, from_y, distance)
    }
}

pub fn single_impact(
    w: &mut BattleWorld,
    p: EntityRef,
    target: EntityRef,
    damage: i32,
    tower_damage: i32,
    hit_id: i32,
) {
    let view = &w.we(target).target_view;
    if damage < 1 || !view.hit_points_present {
        return;
    }
    let dealt = if view.crown_tower_target { tower_damage } else { damage };
    let pr = w.proj(p);
    let direction_x = pr.aim_x - pr.start_x;
    let direction_y = pr.aim_y - pr.start_y;
    let target = pr.target.expect("a single impact has a target");
    w.hits.deal_projectile_hit(p, target, dealt, hit_id, direction_x, direction_y);
}
