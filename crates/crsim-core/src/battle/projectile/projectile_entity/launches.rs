//! A projectile's launches, casts and launch names (construction: construct.rs).

use super::{STEP_MS, ProjectileEntity, place};
use crate::battle::data::client_17_456;
use crate::battle::projectile::projectile_chain::ProjectileChainRef;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::world_entity;
use crate::pathfinding::combat::packed_level;
use crate::pathfinding::grid_entities::EntityRef;

impl ProjectileEntity {
    pub fn name(&self) -> String {
        format!("proj_{}", self.base.id())
    }

    pub fn level(&self) -> i32 {
        packed_level::level(self.packed_level)
    }

    pub fn override_projectile_speed(&mut self, _action: &str, speed: i32) {
        self.speed_override = speed;
    }

    pub fn mark_clone(&mut self) {
        self.clone = true;
    }

    pub fn step_delay(&mut self) {
        self.delay_ms = self.delay_ms.max(STEP_MS) - STEP_MS;
    }
}

pub fn join_chain(w: &mut BattleWorld, me: EntityRef, chain: ProjectileChainRef, x: i32, y: i32) {
    let p = w.proj_mut(me);
    p.chain = Some(chain);
    p.ring_x = x;
    p.ring_y = y;
    w.projectile_chains[chain.0 as usize].mark_ring_points();
}

#[allow(clippy::too_many_arguments)]
pub fn launch(
    w: &mut BattleWorld,
    me: EntityRef,
    launcher: EntityRef,
    target: Option<EntityRef>,
    sx: i32,
    sy: i32,
    sz: i32,
    hx: i32,
    hy: i32,
) {
    let (vx, vy, level) = {
        let l = w.we(launcher);
        (l.view.x, l.view.y, l.packed_level)
    };
    place(w, me, Some(launcher), Some(launcher), target, level, sx, sy, sz, hx, hy, vx, vy);
    crate::trace!(w, "Projectile_launch", w.base_id(launcher), w.proj(me).data.name.as_str(), target.map(|t| w.base_id(t)), hx, hy);
    let data = w.proj(me).data.clone();
    if data.random_delay_ms >= 1 {
        let delay = w.random.next(data.random_delay_ms, "ProjectileEntity.launch:416");
        w.proj_mut(me).delay_ms = delay;
    }
    if data.pingpong_visual_time_ms >= 1 {
        let l = w.we_mut(launcher);
        l.targeting.visit_suspended = true;
        l.targeting.resume_delay_elapsed_ms = 0;
        l.targeting.resume_delay_ms = data.pingpong_visual_time_ms;
        let step = l.buffs.hit_speed(STEP_MS);
        if client_17_456::plays(w.records().tables().version()) {
            w.we_mut(launcher).held = Some(me);
        }
        w.proj_mut(me).pingpong_step_ms = step;
    } else if data.drag_back_speed >= 1 {
        world_entity::hold(w, launcher, me);
    }
}

#[allow(clippy::too_many_arguments)]
pub fn launch_from_unit(
    w: &mut BattleWorld,
    me: EntityRef,
    unit: EntityRef,
    play: i32,
    sx: i32,
    sy: i32,
    sz: i32,
    hx: i32,
    hy: i32,
) {
    launch(w, me, unit, None, sx, sy, sz, hx, hy);
    w.proj_mut(me).deploy_index = play;
}

#[allow(clippy::too_many_arguments)]
pub fn cast(
    w: &mut BattleWorld,
    me: EntityRef,
    king: EntityRef,
    card_level: i32,
    sx: i32,
    sy: i32,
    sz: i32,
    hx: i32,
    hy: i32,
    delay_ms: i32,
    play: i32,
) {
    refuse_unit_only(w, me, "cast");
    place(w, me, Some(king), Some(king), None, card_level, sx, sy, sz, hx, hy, sx, sy);
    let p = w.proj_mut(me);
    p.delay_ms = delay_ms;
    p.deploy_index = play;
}

pub fn cast_mirrored(w: &mut BattleWorld, me: EntityRef, source: EntityRef, hx: i32, hy: i32) {
    refuse_unit_only(w, me, "thrown by a mirrored extra spell");
    let s = w.proj(source);
    let Some(owner) = s.owner else {
        crate::refuse!("{} mirrors {}, which has no owner, not modelled", w.proj(me).data.name, s.name());
    };
    let (level, x, y, z, deploy) = (s.packed_level, s.x, s.y, s.z, s.deploy_index);
    place(w, me, Some(owner), Some(owner), None, level, x, y, z, hx, hy, x, y);
    let p = w.proj_mut(me);
    p.delay_ms = 0;
    p.deploy_index = deploy;
}

pub fn launch_across(
    w: &mut BattleWorld,
    me: EntityRef,
    source: EntityRef,
    sx: i32,
    sy: i32,
    hx: i32,
    hy: i32,
) {
    refuse_unit_only(w, me, "shot by a projectile");
    let s = w.proj(source);
    let (root, level, x, y, deploy) = (s.root, s.packed_level, s.x, s.y, s.deploy_index);
    place(w, me, None, root, None, level, sx, sy, 0, hx, hy, x, y);
    let p = w.proj_mut(me);
    p.delay_ms = 0;
    p.deploy_index = deploy;
}

#[allow(clippy::too_many_arguments)]
pub fn launch_from_area(
    w: &mut BattleWorld,
    me: EntityRef,
    area: EntityRef,
    target: Option<EntityRef>,
    sx: i32,
    sy: i32,
    sz: i32,
    hx: i32,
    hy: i32,
) {
    refuse_unit_only(w, me, "launched by an area effect");
    let a = w.aoe(area);
    let (level, ax, ay, cast_id) = (a.packed_level, a.x, a.y, a.cast_id);
    place(w, me, None, None, target, level, sx, sy, sz, hx, hy, ax, ay);
    w.proj_mut(me).area_launcher = Some(area);
    // A spawn request's projectile takes its source's play ids (FUN_012b069c -> GameObject_setPlayIds 0x12ba1c8).
    w.proj_mut(me).cast_id = cast_id;
}

pub fn launch_at_signal(
    w: &mut BattleWorld,
    me: EntityRef,
    launcher: EntityRef,
    signal: EntityRef,
    sx: i32,
    sy: i32,
    sz: i32,
) {
    refuse_unit_only(w, me, "fired at a signal");
    let data = &w.proj(me).data;
    if data.homing || data.homing_time_ms >= 1 || data.drag_back_speed >= 1 {
        crate::refuse!("{} homes or hooks and is fired at a signal, not modelled", data.name);
    }
    let (vx, vy, level) = {
        let l = w.we(launcher);
        (l.view.x, l.view.y, l.packed_level)
    };
    let (gx, gy) = {
        let s = w.aoe(signal);
        (s.x, s.y)
    };
    place(w, me, Some(launcher), Some(launcher), None, level, sx, sy, sz, gx, gy, vx, vy);
    w.proj_mut(me).area_target = Some(signal);
}

pub fn drop_onto(w: &mut BattleWorld, me: EntityRef, area: EntityRef, sz: i32, speed: i32) {
    let (ax, ay, cast_id) = {
        let a = w.aoe(area);
        (a.x, a.y, a.cast_id)
    };
    launch_from_area(w, me, area, None, ax, ay, sz, ax, ay);
    let p = w.proj_mut(me);
    p.area_target = Some(area);
    p.speed_override = speed;
    p.cast_id = cast_id;
}

pub fn target_name(w: &BattleWorld, me: EntityRef) -> Option<String> {
    let p = w.proj(me);
    if let Some(target) = p.target {
        return Some(w.we(target).name().to_owned());
    }
    p.area_target.and_then(|a| w.aoe(a).name.clone())
}

pub fn launcher_name(w: &BattleWorld, me: EntityRef) -> Option<String> {
    let p = w.proj(me);
    if let Some(owner) = p.owner {
        return Some(w.we(owner).name().to_owned());
    }
    p.area_launcher.and_then(|a| w.aoe(a).name.clone())
}

pub fn refuse_unit_only(w: &BattleWorld, me: EntityRef, how: &str) {
    let data = &w.proj(me).data;
    if data.pingpong_visual_time_ms >= 1 {
        crate::refuse!("{} is a pingpong projectile {how} without a unit, not modelled", data.name);
    }
    if data.random_delay_ms >= 1 {
        crate::refuse!("{} has a random delay and is {how} without a unit, not modelled", data.name);
    }
}

pub fn launch_spawned(w: &mut BattleWorld, me: EntityRef, parent: EntityRef, hx: i32, hy: i32) {
    refuse_unit_only(w, me, "spawned");
    let pa = w.proj(parent);
    let (new_projectile, group_id, root, level) =
        (pa.data.chain_is_new_projectile, pa.group_id, pa.root, pa.packed_level);
    let (x, y, aim_z, spawn_chain, deploy, cast_id) =
        (pa.x, pa.y, pa.aim_z, pa.spawn_chain, pa.deploy_index, pa.cast_id);
    let p = w.proj_mut(me);
    p.spawned_by_impact = true;
    p.impact_parent = Some(parent);
    if !new_projectile {
        p.group_id = group_id;
    }
    place(w, me, None, root, None, level, x, y, aim_z, hx, hy, x, y);
    let p = w.proj_mut(me);
    p.spawn_chain = spawn_chain - 1;
    p.deploy_index = deploy;
    p.cast_id = cast_id;
}
