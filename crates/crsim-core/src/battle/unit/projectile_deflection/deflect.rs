//! The refusals of a deflection, the deflection itself and
//! its turn, and the spell gates' owner and tower searches.

use crate::battle::battle_entity::KIND_CHARACTER;
use crate::battle::projectile::projectile_data::ProjectileData;
use crate::battle::projectile::projectile_entity;
use crate::battle::projectile::projectile_flight::AskerViews;
use crate::pathfinding::target::reference_validator;
use crate::battle::spawn::spawn_host;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::math::fixed_math;

use crate::battle::data::client_17_456;

use super::{DOUBLE_DEFLECT_SPELL_MIN_DISTANCE, Turn, apply_turn, piercing_body, rolling_body, spell_like};

/// Turned back along its own line (`Turn::Rolling`). libg's turn 0x12b89d0 does so for any InvertDirection
/// projectile, not only for a rolling body.
fn inverts(w: &BattleWorld, data: &ProjectileData) -> bool {
    rolling_body(data)
        || ((data.deflect_behaviour & ProjectileData::INVERT_DIRECTION) != 0
            && client_17_456::plays(w.records().tables().version()))
}

/// 17.456 LogicAreaEffect_deflect 0x12a0a54 takes the spell path for bit 8 whatever the body radius.
fn spells(w: &BattleWorld, data: &ProjectileData) -> bool {
    spell_like(data)
        || ((data.deflect_behaviour & !ProjectileData::CHECK_ONLY_TARGET_POSITION)
            == ProjectileData::USE_SPELLS_TOWER_DAMAGE_MUL
            && client_17_456::plays(w.records().tables().version()))
}

pub fn refuse_deflection(w: &BattleWorld, deflector: EntityRef, projectile: EntityRef) {
    let p = w.proj(projectile);
    let data = &p.data;
    let pingpong = data.pingpong_visual_time_ms >= 1;
    let spell_like = spells(w, data);
    let rolling = inverts(w, data);
    let piercing = piercing_body(data);
    let hooking = data.drag_back_speed >= 1;
    let behaviour = data.deflect_behaviour & !ProjectileData::IGNORE_HEIGHT;
    if (behaviour != 0 && !spell_like && !rolling)
        || (data.deflect_radius != 0
            && !spell_like
            && data.spawn_character.is_some()
            && p.deflections >= 1)
        || (data.projectile_radius_y != 0 && !rolling)
        || data.chained_hit_radius >= 1
        || (data.homing_like() && !pingpong && !rolling && !spell_like && !data.check_collisions && !piercing)
        || (data.homing_time_ms >= 1 && !piercing && !hooking)
        || (hooking && p.hooked && !client_17_456::plays(w.records().tables().version()))
        || (data.spawn_projectile.is_some() && data.spawn_axis_y)
        || (p.chain.is_some() && !spell_like)
    {
        crate::refuse!(
            "{} ({}) flies within {} ({}), whose deflection of it is not modelled",
            p.name(),
            data.name,
            spawn_host::name(w, deflector),
            w.aoe(deflector).data.name
        );
    }
}

pub fn deflect(w: &mut BattleWorld, deflector: EntityRef, projectile: EntityRef) -> bool {
    let p = w.proj(projectile);
    if p.released || (w.aoe(deflector).side & 1) == (p.side & 1) {
        return false;
    }
    let group = p.group;
    let as_one = group.is_some_and(|g| w.projectile_groups[g.0 as usize].deflects_as_one);
    if as_one && group.and_then(|g| w.projectile_groups[g.0 as usize].first()) != Some(projectile) {
        return false;
    }
    refuse_deflection(w, deflector, projectile);
    let p = w.proj(projectile);
    let data = p.data.clone();
    let spell_like = spells(w, &data);
    let source = p.root;
    let area_source = if source.is_none() && spell_like && p.area_launcher.is_some() {
        p.area_launcher
    } else {
        None
    };
    // Without a target 0x12a0a54 searches the nearest enemy as for a rooted spell.
    let targetless = p.area_target.is_none() && client_17_456::plays(w.records().tables().version());
    if area_source.is_some() && !targetless && p.area_target != area_source {
        crate::refuse!(
            "{} deflects {}, launched by an area effect it was not dropped onto, which is not modelled",
            spawn_host::name(w, deflector),
            p.name()
        );
    }
    if spell_like && (source.is_some() || area_source.is_some()) && near_owner(w, deflector, projectile) {
        return false;
    }
    let parent = match w.aoe(deflector).follow {
        Some(follow) if w.as_we(follow).is_some() => follow,
        _ => crate::refuse!(
            "{} deflects without an object it follows, which is not modelled",
            spawn_host::name(w, deflector)
        ),
    };
    let rolling = inverts(w, &data);
    let rootless = !rolling && source.is_none() && area_source.is_none();
    let p = w.proj(projectile);
    let king_search = !rolling
        && !rootless
        && !spell_like
        && source.is_some_and(|s| w.we(s).data.king)
        && p.target.is_none();
    let mut tower = None;
    // Native-derived: a king-cast projectile sent at the king tower is not refused; a native
    // capture plays the search as written.
    if (spell_like && !rootless && p.target.is_none() && p.area_target.is_none()) || king_search {
        tower = nearest_enemy_crown_tower(w, deflector, projectile);
    }
    let parent_id = w.base_id(parent);
    // A deflector that stops on deflecting spares its parent the hit (craft MFB: the Golem keeps 5120).
    let stops = w.aoe(deflector).data.stop_on_deflect;
    if !stops
        && w.we(parent).hit_points.is_some()
        && !w.proj(projectile).hit_ids.contains(&parent_id)
        && area_owner_validates(w, projectile, parent, false, false, false, true)
    {
        let hit_id = w.next_hit_id();
        let mut damage = w.proj(projectile).undeflected_damage();
        if projectile_entity::has_action_holder(w, projectile) {
            let crown_tower = w.we(parent).view.crown_tower;
            damage = projectile_entity::listened_damage(w, projectile, damage, hit_id, crown_tower, Some(parent));
        }
        let chain = w.proj(projectile).chain;
        let listed = group.is_some_and(|g| w.projectile_groups[g.0 as usize].dooms(parent_id))
            || chain.is_some_and(|c| w.projectile_chains[c.0 as usize].hit_ids.contains(&parent_id));
        if !listed {
            w.hits.queue_deflected_hit(projectile, parent, damage, hit_id);
        }
        if let Some(g) = group {
            w.projectile_groups[g.0 as usize].doom(parent_id);
        }
        if let Some(c) = chain {
            let hit_ids = &mut w.projectile_chains[c.0 as usize].hit_ids;
            if !hit_ids.contains(&parent_id) {
                hit_ids.push(parent_id);
            }
        }
    }
    let mut sent_at = None;
    let turn = if rolling {
        Turn::Rolling { parent }
    } else if rootless {
        let p = w.proj(projectile);
        Turn::AtPoint { parent, x: p.start_x, y: p.start_y }
    } else if let Some(t) = tower {
        Turn::AtEntity { parent, at: t }
    } else if let Some(source) = source {
        let back_at = w.as_ch(source).and_then(|rider| rider.parent).unwrap_or(source);
        sent_at = if data.drag_back_speed >= 1 { None } else { Some(back_at) };
        Turn::Back { parent, back_at }
    } else {
        Turn::AtEntity { parent, at: area_source.expect("a projectile with a root or an area source") }
    };
    if as_one && let Some(g) = group {
        for member in w.projectile_groups[g.0 as usize].members() {
            turn_once(w, member, turn);
        }
    }
    turn_once(w, projectile, turn);
    if rootless {
        projectile_entity::finish_rootless(w, projectile);
    }
    let tick = w.tick;
    let (deflector_id, projectile_id) = (w.base_id(deflector), w.base_id(projectile));
    let sent_at_id = sent_at.map(|s| w.base_id(s));
    w.events.projectile_deflected(tick, deflector_id, projectile_id, parent_id, sent_at_id);
    if stops {
        w.aoe_mut(deflector).end();
    }
    true
}

pub fn turn_once(w: &mut BattleWorld, projectile: EntityRef, turn: Turn) {
    if w.proj(projectile).released {
        return;
    }
    apply_turn(w, turn, projectile);
    if w.proj(projectile).deflections > w.global_number("MAX_DEFLECTION_TIMES") {
        projectile_entity::finish_over_deflected(w, projectile);
    }
}

/// `&mut`: `globalNumber` caches.
pub fn near_owner(w: &mut BattleWorld, deflector: EntityRef, projectile: EntityRef) -> bool {
    let p = w.proj(projectile);
    let Some(owner) = p.owner else {
        return false;
    };
    if p.deflections < 1 || w.we(owner).kind() != KIND_CHARACTER {
        return false;
    }
    let least = w.global_number(DOUBLE_DEFLECT_SPELL_MIN_DISTANCE);
    let (a, o) = (w.aoe(deflector), &w.we(owner).view);
    let squared = fixed_math::guarded_sum_of_squares(o.x - a.x, o.y - a.y);
    squared < least.wrapping_mul(least)
}

/// `&mut`: the shared validator runs on the projectile's area owner (`area_owner_validates`).
pub fn nearest_enemy_crown_tower(
    w: &mut BattleWorld,
    deflector: EntityRef,
    projectile: EntityRef,
) -> Option<EntityRef> {
    let mut best = None;
    let mut best_squared = fixed_math::INT_MAX;
    let entities = w.holder.entities().to_vec();
    for candidate in entities {
        let Some(c) = w.as_we(candidate) else {
            continue;
        };
        if !(c.data.king || c.data.summoner_tower)
            || (c.side() & 1) == (w.aoe(deflector).side & 1)
            || w.proj(projectile).hit_ids.contains(&w.base_id(candidate))
            || !area_owner_validates(w, projectile, candidate, true, false, false, true)
        {
            continue;
        }
        let (a, v) = (w.aoe(deflector), &w.we(candidate).view);
        let squared = fixed_math::guarded_sum_of_squares(a.x - v.x, a.y - v.y);
        if squared < best_squared {
            best = Some(candidate);
            best_squared = squared;
        }
    }
    best
}

/// `ReferenceValidator::shared_validate` of the projectile's area owner against the target's view,
/// over the world's validator queries: the owner asks through its fresh view (as impact.rs does).
#[allow(clippy::too_many_arguments)]
fn area_owner_validates(
    w: &mut BattleWorld,
    projectile: EntityRef,
    target: EntityRef,
    skip_team_check: bool,
    only_buildings: bool,
    acceptance_flag: bool,
    mode: bool,
) -> bool {
    let owner = projectile_entity::area_owner(w, projectile);
    let view = projectile_entity::area_owner_view(w, projectile);
    let views = AskerViews::new(w, projectile, view);
    reference_validator::shared_validate(
        &owner,
        Some(target),
        skip_team_check,
        only_buildings,
        acceptance_flag,
        mode,
        &views,
        &views.inner,
    )
}
