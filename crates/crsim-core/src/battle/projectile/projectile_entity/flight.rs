//! A projectile's placement, aim, hops, deflection and flight state.

use super::{HOP_DELAY_MS, ProjectileEntity, action_holder, build_own, hand_back_pending};
use super::{finish_over_deflected, register_pending};
use crate::battle::action::action_holder::{self as holders, OWN_DELAY};
use crate::battle::action::battle_action::Action;
use crate::battle::projectile::projectile_data::ProjectileData;
use crate::battle::spawn::spawn_host;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::world_entity::{self, build_action, thrown};
use crate::pathfinding::combat::packed_level;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::math::fixed_math;

impl ProjectileEntity {
    pub fn aim(&mut self, origin_x: i32, origin_y: i32, hx: i32, hy: i32) {
        self.aim_x = hx;
        self.aim_y = hy;
        if !self.data.homing_like() && self.data.projectile_range < 1 {
            return;
        }
        let mut vec = [hx - origin_x, hy - origin_y];
        fixed_math::normalize(&mut vec, self.data.projectile_range);
        self.target = None;
        self.aim_x = origin_x + vec[0];
        self.aim_y = origin_y + vec[1];
    }

    pub fn move_to(&mut self, new_x: i32, new_y: i32, new_z: i32) {
        self.x = new_x;
        self.y = new_y;
        self.z = new_z;
    }

    pub fn mark_target_held_in_flight(&mut self) {
        self.target_held_in_flight = true;
    }

    pub fn hook(&mut self) {
        self.hooked = true;
    }

    pub fn set_aim(&mut self, new_aim_x: i32, new_aim_y: i32, new_aim_z: i32) {
        self.aim_x = new_aim_x;
        self.aim_y = new_aim_y;
        self.aim_z = new_aim_z;
    }

    pub fn set_start(&mut self, new_start_x: i32, new_start_y: i32) {
        self.start_x = new_start_x;
        self.start_y = new_start_y;
    }

    pub fn drop_target(&mut self) {
        self.target = None;
    }

    pub fn forget_homing_target(&mut self) {
        self.homing_target = None;
        self.homing_time_ms = 0;
    }
}

#[allow(clippy::too_many_arguments)]
pub fn place(
    w: &mut BattleWorld,
    me: EntityRef,
    launcher: Option<EntityRef>,
    root_owner: Option<EntityRef>,
    target: Option<EntityRef>,
    launcher_level: i32,
    sx: i32,
    sy: i32,
    sz: i32,
    hx: i32,
    hy: i32,
    origin_x: i32,
    origin_y: i32,
) {
    let data = w.proj(me).data.clone();
    let launcher_id = launcher.map_or(0, |l| w.base_id(l));
    let p = w.proj_mut(me);
    p.packed_level = packed_level::pack(launcher_level, &data.rarity);
    p.x = sx;
    p.y = sy;
    p.z = sz;
    p.target = target;
    p.owner = launcher;
    p.owner_id = launcher_id;
    p.root = root_owner;
    p.spawn_chain = data.spawn_chain;
    let deflections = p.deflections;
    let aims_from_itself = deflections >= 1
        && (data.homing_like() || data.projectile_range >= 1)
        && (data.deflect_behaviour & ProjectileData::INVERT_DIRECTION) == 0
        && data.pingpong_visual_time_ms < 1
        && !data.check_collisions;
    if aims_from_itself {
        p.aim(sx, sy, hx, hy);
    } else if deflections >= 1 {
        p.aim_x = hx;
        p.aim_y = hy;
    } else {
        p.aim(origin_x, origin_y, hx, hy);
    }
    p.start_x = p.x;
    p.start_y = p.y;
    p.start_z = p.z;
    // Reads the parameter here, which aim() does not clear.
    if let Some(t) = target
        && data.homing_time_ms >= 1
    {
        let (tx, ty) = (w.we(t).view.x, w.we(t).view.y);
        let p = w.proj_mut(me);
        let dx = tx - p.start_x;
        let dy = ty - p.start_y;
        if fixed_math::guarded_distance(dx, dy) > data.homing_min_distance {
            p.homing_target = Some(t);
            p.homing_time_ms = data.homing_time_ms;
        }
    }
    let p = w.proj_mut(me);
    if data.min_distance != 0 && (deflections < 1 || aims_from_itself) {
        let mut vec = [p.aim_x - p.start_x, p.aim_y - p.start_y];
        if fixed_math::guarded_distance(vec[0], vec[1]) < data.min_distance {
            fixed_math::normalize(&mut vec, data.min_distance);
            p.aim_x = p.start_x + vec[0];
            p.aim_y = p.start_y + vec[1];
        }
    }
    let spawned = data.spawn_projectile.as_ref().map(|name| {
        let records = w.records.clone().expect("a world with records");
        thrown(records.projectile(name))
    });
    if data.homing_like() {
        let p = w.proj_mut(me);
        p.aim_z = p.start_z;
    } else if let Some(s) = spawned.as_ref().filter(|s| s.homing_like()) {
        w.proj_mut(me).aim_z = if s.projectile_radius_y == 0 {
            s.projectile_radius
        } else {
            s.projectile_radius.min(s.projectile_radius_y)
        };
    } else if (spawned.is_some() || w.proj(me).spawned_by_impact) && w.proj(me).group_id == 0 {
        let id = w.next_projectile_group_id();
        w.proj_mut(me).group_id = id;
    }
    let p = w.proj_mut(me);
    if data.constant_height != 0 {
        p.z = data.constant_height;
        p.start_z = p.z;
        p.aim_z = p.z;
    }
    if data.chained_hit_radius >= 1 {
        p.chained_hits += 1;
        if let Some(t) = p.target {
            let id = w.base_id(t);
            w.proj_mut(me).hit_ids.push(id);
        }
    }
    let now = w.proj(me).target.filter(|_| data.homing).map(|t| (w.we(t).view.x, w.we(t).view.y));
    let p = w.proj_mut(me);
    let dx = now.map_or(p.aim_x, |n| n.0) - p.x;
    let dy = now.map_or(p.aim_y, |n| n.1) - p.y;
    p.facing = if fixed_math::guarded_distance(dx, dy) >= 1 {
        fixed_math::angle_of_vector(dx, dy)
    } else {
        0
    };
    if p.homing_time_ms >= 1 {
        p.start_x = origin_x;
        p.start_y = origin_y;
    }
}

pub fn hop(w: &mut BattleWorld, me: EntityRef, next: EntityRef) {
    let p = w.proj_mut(me);
    let hx = 2 * p.aim_x - p.start_x;
    let hy = 2 * p.aim_y - p.start_y;
    p.target = None;
    let orphaned = p.owner.is_none();
    let (owner, root, level, x, y, aim_z) = (p.owner, p.root, p.packed_level, p.x, p.y, p.aim_z);
    place(w, me, owner, root, Some(next), level, x, y, aim_z, hx, hy, x, y);
    if orphaned {
        let id = w.base_id(me);
        w.proj_mut(me).owner_id = id;
    }
    register_pending(w, me);
    let p = w.proj_mut(me);
    p.released = false;
    p.delay_ms = HOP_DELAY_MS;
}

pub fn deflect(w: &mut BattleWorld, me: EntityRef, deflector: EntityRef, source: EntityRef) {
    let (ax, ay) = (w.we(source).view.x, w.we(source).view.y);
    turn_around(w, me, deflector, Some(source), ax, ay);
}

pub fn deflect_at(w: &mut BattleWorld, me: EntityRef, deflector: EntityRef, px: i32, py: i32) {
    turn_around(w, me, deflector, None, px, py);
}

pub fn turn_around(
    w: &mut BattleWorld,
    me: EntityRef,
    deflector: EntityRef,
    source: Option<EntityRef>,
    px: i32,
    py: i32,
) {
    let data = w.proj(me).data.clone();
    if let Some(row) = &data.action_on_deflector {
        let on_deflector = build_action(w, deflector, row);
        if !matches!(w.tree(on_deflector.tree).get(on_deflector.id), Action::TakeDamage(_)) {
            crate::refuse!(
                "{} is deflected, which runs {row} on its deflector, not modelled",
                w.proj(me).name()
            );
        }
        let holder = world_entity::action_holder(w, deflector);
        let cause = action_holder(w, me);
        holders::schedule_caused(w, holder, on_deflector, OWN_DELAY, false, Some(cause));
    }
    if let Some(row) = &data.custom_deflect_action {
        let custom = build_own(w, me, row);
        let holder = action_holder(w, me);
        let cause = world_entity::action_holder(w, deflector);
        holders::schedule_caused(w, holder, custom, OWN_DELAY, false, Some(cause));
        return;
    }
    if data.drag_back_speed >= 1 {
        finish_over_deflected(w, me);
        return;
    }
    let p = w.proj(me);
    if data.pingpong_visual_time_ms >= 1
        && p.deflections == 0
        && let Some(owner) = p.owner
    {
        world_entity::pingpong_deflected(w, owner, me);
    }
    if data.homing && w.proj(me).target.is_some() {
        hand_back_pending(w, me);
    }
    let side = w.we(deflector).side();
    let cast_id = spawn_host::cast_id(w, deflector);
    let (fx, fy) = (w.we(deflector).view.x, w.we(deflector).view.y);
    let p = w.proj_mut(me);
    p.target = None;
    p.root = None;
    p.deflections += 1;
    p.pingpong_time_ms = 0;
    p.side = side;
    p.cast_id = cast_id;
    let (level, x, y, z) = (p.packed_level, p.x, p.y, p.z);
    place(w, me, Some(deflector), Some(deflector), source, level, x, y, z, px, py, fx, fy);
    if data.random_delay_ms >= 1 {
        let delay = w.random.next(data.random_delay_ms, "ProjectileEntity.turnAround:994");
        w.proj_mut(me).delay_ms = delay;
    }
    register_pending(w, me);
}

