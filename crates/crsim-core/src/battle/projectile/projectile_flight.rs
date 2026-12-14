//! A projectile's step: homing, hooks, sweeps, arrival and impact.
//! Split: projectile_flight/impact.rs holds arrive..singleImpact; asker_views.rs the area's views.

mod asker_views;
mod impact;

pub use asker_views::*;
pub use impact::*;

use crate::battle::projectile::projectile_data::ProjectileData;
use crate::battle::projectile::projectile_entity::{self as pe, STEP_MS};
use crate::battle::unit::battle_world::{BattleWorld, HOOK_PULL_SPEED_FLOOR, MIN_HOOK_SPEED_FLOOR};
use crate::battle::unit::projectile_deflection;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state as states;
use crate::pathfinding::math::fixed_math;

pub const PERCENT: i32 = 100;

pub fn fly(w: &mut BattleWorld, p: EntityRef) {
    let data = w.proj(p).data.clone();
    if w.proj_mut(p).take_first_visit() {
        w.initial_collision_check(p);
        if data.flight_area_effect {
            w.flight_area_effect(p);
        }
    }
    if data.use_custom_movement {
        return;
    }
    if w.proj(p).homing_time_ms >= 1 {
        match w.proj(p).homing_target {
            None => w.proj_mut(p).homing_time_ms = 0,
            Some(h) if w.we(h).view.state == states::INGAME_PATHFIND => {
                w.proj_mut(p).forget_homing_target();
            }
            Some(h) => {
                let (hx, hy) = (w.we(h).view.x, w.we(h).view.y);
                let pr = w.proj_mut(p);
                pr.aim(pr.start_x, pr.start_y, hx, hy);
                pr.homing_time_ms -= STEP_MS;
            }
        }
    }
    if w.proj(p).delay_ms >= 1 {
        w.proj_mut(p).step_delay();
        return;
    }
    if let Some(unit) = w.proj(p).target
        && w.as_ch(unit).is_some()
        && w.we(unit).view.state == states::INGAME_PATHFIND
        && data.allow_reset_target
    {
        w.target_routing_in_flight(p, unit);
    }
    let drags = data.drag_back_speed >= 1;
    if drags && (w.owner_lost(p) || w.hook_target_lost(p)) {
        w.hook_ended(p);
        pe::release(w, p);
        return;
    }
    if !w.proj(p).hooked {
        snap_to_target(w, p);
    }
    let pr = w.proj(p);
    let mut remaining = fixed_math::guarded_distance(pr.x - pr.aim_x, pr.y - pr.aim_y);
    if data.consider_z_distance {
        remaining += (pr.aim_z - pr.z).wrapping_abs();
    }
    let mut speed = if pr.hooked { data.drag_back_speed } else { data.speed };
    if pr.speed_override > 0 {
        speed = pr.speed_override;
    }
    let mut drags_owner = false;
    let mut hookable = true;
    if drags {
        let target = w.proj(p).target;
        let held = w.hook_target_held(p);
        if held && !w.proj(p).hooked {
            w.proj_mut(p).mark_target_held_in_flight();
        }
        if w.proj(p).hooked {
            let owner = w.proj(p).owner.expect("a hooked projectile has an owner");
            if w.we(owner).view.state == states::FOLLOWING_REMOVED_BUILDING {
                speed = 0;
                drags_owner = true;
            } else {
                if held {
                    if crate::battle::data::client_17_456::plays(w.records().tables().version()) {
                        w.let_go_held_hook(p);
                    } else {
                        w.refuse_locked_hook(p);
                    }
                }
                if let Some(target) = target
                    && data.drag_back_as_attractor
                {
                    speed = attracted(w, target, speed, HOOK_PULL_SPEED_FLOOR);
                }
            }
        }
        hookable = !held && !w.hook_kept_off(p);
    }
    if data.pingpong_visual_time_ms >= 1 && w.proj(p).deflections == 0 {
        if w.proj(p).pingpong_time_ms >= data.pingpong_visual_time_ms {
            arrive(w, p, hookable);
        } else {
            sweep(w, p);
        }
        return;
    }
    if remaining <= speed {
        arrive(w, p, hookable);
    } else if drags_owner {
        drag_owner(w, p);
    } else {
        advance(w, p, remaining, speed);
        let (x, y, z, deflections) = {
            let pr = w.proj(p);
            (pr.x, pr.y, pr.z, pr.deflections)
        };
        if data.homing_like() {
            w.cell_pass(p, x, y, 0);
        } else if (data.deflect_behaviour & ProjectileData::CHECK_ONLY_TARGET_POSITION) == 0
            || deflections != 0
        {
            projectile_deflection::deflect_pass(w, p, x, y, z);
        }
    }
}

pub fn attracted(w: &mut BattleWorld, target: EntityRef, step: i32, floor: i32) -> i32 {
    w.we(target).data.speed.max(floor) * step / PERCENT
}

pub fn drag_owner(w: &mut BattleWorld, p: EntityRef) {
    let data = w.proj(p).data.clone();
    let owner = w.proj(p).owner.expect("a dragging projectile has an owner");
    let target = w.proj(p).target;
    let ox = w.we(owner).view.x;
    let oy = w.we(owner).view.y;
    let (px, py) = (w.proj(p).x, w.proj(p).y);
    let gap = fixed_math::guarded_distance(px - ox, py - oy);
    let mut reach = w.we(owner).view.collision_radius;
    if let Some(target) = target {
        reach += w.we(target).view.collision_radius;
    }
    if gap <= reach {
        pe::release(w, p);
        w.hook_request(p, owner, states::MOVING);
        return;
    }
    let mut step = data.drag_back_speed;
    if let Some(target) = target
        && data.drag_back_as_attractor
    {
        step = if w.we(target).view.building {
            data.drag_self_speed
        } else {
            attracted(w, target, step, MIN_HOOK_SPEED_FLOOR)
        };
    }
    let nx = fixed_math::div_or_zero(step * (px - ox), gap) + ox;
    let ny = fixed_math::div_or_zero(step * (py - oy), gap) + oy;
    w.drag_to(owner, nx, ny);
}

pub fn hook(w: &mut BattleWorld, p: EntityRef) {
    let data = w.proj(p).data.clone();
    let owner = w.proj(p).owner.expect("a hooking projectile has an owner");
    let target = w.proj(p).target.expect("a hooking projectile has a target");
    let (ox, oy) = (w.we(owner).view.x, w.we(owner).view.y);
    {
        let pr = w.proj_mut(p);
        pr.set_aim(ox, oy, pr.aim_z);
        pr.set_start(pr.x, pr.y);
        pr.move_to(pr.x, pr.y, 0);
        pr.hook();
    }
    if w.we(target).view.building {
        w.hook_request(p, owner, states::FOLLOWING_REMOVED_BUILDING);
        w.follow(owner, p);
    } else {
        w.put_down(p, target);
        w.hook_request(p, target, states::FOLLOWING_REMOVED);
        w.follow(target, p);
        w.hook_request(p, owner, states::COMPONENTS_DISABLED);
    }
    let radii = w.we(target).view.collision_radius + w.we(owner).view.collision_radius;
    let pr = w.proj_mut(p);
    let mut vec = [pr.aim_x - pr.start_x, pr.aim_y - pr.start_y];
    let length = fixed_math::guarded_distance(vec[0], vec[1]);
    fixed_math::normalize(&mut vec, length - data.drag_margin - radii);
    pr.set_aim(vec[0] + pr.start_x, vec[1] + pr.start_y, pr.aim_z);
    impact(w, p);
}

pub fn snap_to_target(w: &mut BattleWorld, p: EntityRef) {
    let target = pe::target_view(w, p);
    let Some(target) = target else { return };
    if !w.proj(p).data.homing {
        return;
    }
    let view = &w.we(target).view;
    let (tx, ty, tz) = (view.x, view.y, view.z_total());
    w.proj_mut(p).set_aim(tx, ty, tz);
}

pub fn sweep(w: &mut BattleWorld, p: EntityRef) {
    let total = w.proj(p).data.pingpong_visual_time_ms;
    let before = w.proj(p).pingpong_time_ms;
    let half = total >> 1;
    let after = before + w.proj(p).pingpong_step_ms;
    w.proj_mut(p).pingpong_time_ms = after;
    if after >= half && before < half {
        w.proj_mut(p).hit_ids.clear();
        return;
    }
    let pr = w.proj(p);
    let x = pr.x;
    let y = pr.y;
    let sine = fixed_math::sine1024(fixed_math::div(after * 180, total));
    let nx = pr.start_x + shift_toward_zero(sine * (pr.aim_x - pr.start_x));
    let ny = pr.start_y + shift_toward_zero(sine * (pr.aim_y - pr.start_y));
    let distance = fixed_math::isqrt(fixed_math::guarded_sum_of_squares(x - pr.start_x, y - pr.start_y));
    w.proj_mut(p).pingpong_distance = distance;
    if w.proj(p).data.homing_like() {
        w.cell_pass(p, x, y, 0);
    }
    let pr = w.proj_mut(p);
    pr.move_to(nx, ny, pr.z);
}

pub fn shift_toward_zero(value: i32) -> i32 {
    (value + if value < 0 { 1023 } else { 0 }) >> 10
}

pub fn advance(w: &mut BattleWorld, p: EntityRef, remaining: i32, speed: i32) {
    let pr = w.proj(p);
    let x = pr.x;
    let y = pr.y;
    let nx = fixed_math::div_or_zero((pr.aim_x - x) * speed, remaining) + x;
    let ny = fixed_math::div_or_zero((pr.aim_y - y) * speed, remaining) + y;
    if pr.data.consider_z_distance {
        let z = pr.z;
        let nz = fixed_math::div_or_zero((pr.aim_z - z) * speed, remaining) + z;
        w.proj_mut(p).move_to(nx, ny, nz);
        return;
    }
    let nz = arc_height(w, p, nx, ny);
    w.proj_mut(p).move_to(nx, ny, nz);
}

pub fn arc_height(w: &mut BattleWorld, p: EntityRef, x: i32, y: i32) -> i32 {
    let data = w.proj(p).data.clone();
    let target = pe::target_view(w, p);
    let mut ax = w.proj(p).aim_x;
    let mut ay = w.proj(p).aim_y;
    if let Some(target) = target
        && data.homing
    {
        ax = w.we(target).view.x;
        ay = w.we(target).view.y;
    }
    let speed = if data.speed > 1 { data.speed } else { 1 };
    let pr = w.proj(p);
    let sx = pr.start_x;
    let sy = pr.start_y;
    let sz = pr.start_z;
    let mut total = fixed_math::div_or_zero(fixed_math::guarded_distance(ax - sx, ay - sy), speed);
    total = if total > 1 { total } else { 1 };
    let t = fixed_math::div_or_zero(fixed_math::guarded_distance(x - sx, y - sy), speed);
    let climb = pr.aim_z - sz;
    let gravity_half = fixed_math::div_or_zero(data.gravity * -500, 1000);
    let linear = fixed_math::div_or_zero(climb * t, total);
    let parabola = (t - total) * t;
    parabola * gravity_half + linear + sz
}
