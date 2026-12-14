//! How a unit's attack, death or action launches its projectiles.

use std::sync::Arc;

use crate::battle::projectile::projectile_data::ProjectileData;
use crate::battle::projectile::projectile_entity::{self as pe, ProjectileEntity};
use crate::battle::projectile::projectile_group::{ProjectileGroup, ProjectileGroupRef};
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::battle::unit::unit_data::UnitData;
use crate::battle::unit::world_entity;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::math::fixed_math;
use crate::pathfinding::target::targeting_state::TargetingState;

pub fn launch(
    w: &mut BattleWorld,
    launcher: EntityRef,
    t: &mut TargetingState,
    target: Option<EntityRef>,
    sequence_index: i32,
    special: bool,
) {
    let unit = w.we(launcher).data.clone();
    let regular = match (&unit.projectile_special, special) {
        (Some(special), true) => Some(special.clone()),
        _ => w.we(launcher).attack_projectile(),
    };
    let Some(mut regular) = regular else {
        if override_projectile(w, launcher).is_some() {
            crate::refuse!("{} fires a buff's projectile in place of none, not modelled", w.we(launcher).name());
        }
        return;
    };
    let first = w.we(launcher).custom_first_projectile();
    // The target's view and its entity share one handle.
    let target_entity = target;
    if first.is_some() && world_entity::picks_projectile(w, launcher) {
        crate::refuse!(
            "{} has its dart picked and a custom first projectile, not modelled",
            w.we(launcher).name()
        );
    }
    let mut override_data = override_projectile(w, launcher);
    if let Some(over) = &override_data
        && (first.is_some() || unit.multiple_projectiles > 1 || world_entity::picks_projectile(w, launcher))
    {
        crate::refuse!(
            "{} fires {} in place of its projectiles with several projectiles, a custom first one or a \
             picked dart, which is not modelled",
            w.we(launcher).name(),
            over.name
        );
    }
    regular = world_entity::hand_projectile(w, launcher, regular, target_entity);
    if let Some(over) = override_data.take() {
        let over = world_entity::hand_projectile(w, launcher, over, target_entity);
        refuse_unmodelled(w, launcher, &over);
        override_data = Some(over);
    } else {
        refuse_unmodelled(w, launcher, &regular);
    }
    if let Some(first) = &first {
        refuse_unmodelled(w, launcher, first);
    }
    let count = unit.multiple_projectiles.max(1);
    let spread = unit.area_damage_radius;
    let step = 360 / count;
    let quarter = spread >> 2;
    let angle_base = if sequence_index == -1 { 0 } else { sequence_index * 90 - 45 };
    let half = ((count as u32) >> 1) as i32;
    let group = unit.group_projectiles.then(|| {
        let r = ProjectileGroupRef(u32::try_from(w.projectile_groups.len()).expect("fewer than 2^32 groups"));
        w.projectile_groups.push(ProjectileGroup::default());
        r
    });
    let mut last: Option<Arc<ProjectileData>> = None;
    for k in 0..count {
        let data = match (&override_data, &first) {
            (Some(over), _) => over.clone(),
            (None, Some(first)) if k == 0 => first.clone(),
            _ => regular.clone(),
        };
        last = Some(data.clone());
        let mut offset = [0, 0];
        let mut fan = 0;
        if k != 0 {
            offset[0] = w.random.next(spread - quarter, "ProjectileLauncher.launch:146") + quarter;
            fixed_math::rotate1024(&mut offset, step * k);
            if let Some(first) = &first
                && first.radius == 0
            {
                if first.circle_scatter {
                    let turn = w.random.next(step, "ProjectileLauncher.launch:151");
                    fixed_math::rotate1024(&mut offset, turn);
                } else if first.line_scatter {
                    fan = if (k & 1) != 0 { (k + 1) >> 1 } else { -((k + 1) >> 1) };
                    offset = line_offset(w, launcher, t, target_entity, fan * spread / count);
                }
            }
        }
        let side = w.we(launcher).side();
        let projectile = ProjectileEntity::new(w, &data, side);
        let projectile = w.push(Slot::Projectile(Box::new(projectile)));
        let hx = t.last_reference_x + offset[0];
        let hy = t.last_reference_y + offset[1];
        launch_one(w, projectile, launcher, &unit, target_entity, hx, hy, angle_base, fan + half);
        w.proj_mut(projectile).cast_id = w.we(launcher).cast_id;
        if let Some(group) = group {
            pe::join_group(w, projectile, group);
        }
        w.launch(projectile);
        world_entity::launched(w, launcher, hx, hy);
    }
    if let (Some(group), Some(last)) = (group, &last)
        && last.deflect_group
    {
        w.projectile_groups[group.0 as usize].deflect_as_one();
    }
}

pub fn override_projectile(w: &mut BattleWorld, launcher: EntityRef) -> Option<Arc<ProjectileData>> {
    let name = w.we(launcher).buffs.override_projectile()?.to_owned();
    Some(world_entity::thrown(w.records().projectile(&name)))
}

pub fn launch_at(w: &mut BattleWorld, projectile: EntityRef, launcher: EntityRef, friend: EntityRef) {
    let data = w.proj(projectile).data.clone();
    refuse_unmodelled(w, launcher, &data);
    let (x, y) = (w.we(friend).view.x, w.we(friend).view.y);
    let unit = w.we(launcher).data.clone();
    launch_one(w, projectile, launcher, &unit, Some(friend), x, y, 0, 0);
}

pub fn launch_thrown(
    w: &mut BattleWorld,
    projectile: EntityRef,
    launcher: EntityRef,
    target: EntityRef,
    sx: i32,
    sy: i32,
    sz: i32,
) {
    let data = w.proj(projectile).data.clone();
    refuse_unmodelled(w, launcher, &data);
    let (x, y) = (w.we(target).view.x, w.we(target).view.y);
    pe::launch(w, projectile, launcher, Some(target), sx, sy, sz, x, y);
}

pub fn launch_on_death(w: &mut BattleWorld, projectile: EntityRef, dying: EntityRef, hx: i32, hy: i32) {
    let data = w.proj(projectile).data.clone();
    refuse_unmodelled(w, dying, &data);
    if data.pingpong_visual_time_ms >= 1 || data.drag_back_speed >= 1 {
        crate::refuse!(
            "{} launches {} as it dies, which its targeting component would hold, not modelled",
            w.we(dying).name(),
            data.name
        );
    }
    let view = &w.we(dying).view;
    let (x, y, z) = (view.x, view.y, view.z);
    pe::launch(w, projectile, dying, None, x, y, z, hx, hy);
}

#[allow(clippy::too_many_arguments)]
pub fn launch_from_action(
    w: &mut BattleWorld,
    projectile: EntityRef,
    owner: EntityRef,
    target: Option<EntityRef>,
    sx: i32,
    sy: i32,
    sz: i32,
    hx: i32,
    hy: i32,
) {
    let data = w.proj(projectile).data.clone();
    refuse_unmodelled(w, owner, &data);
    if data.pingpong_visual_time_ms >= 1 || data.drag_back_speed >= 1 {
        crate::refuse!(
            "{} launches {} from an action, which its targeting component would hold, not modelled",
            w.we(owner).name(),
            data.name
        );
    }
    pe::launch(w, projectile, owner, target, sx, sy, sz, hx, hy);
}

pub fn refuse_unmodelled(w: &mut BattleWorld, launcher: EntityRef, data: &Arc<ProjectileData>) {
    if !data.unmodelled_columns.is_empty() {
        crate::refuse!(
            "{} fires {}, which sets columns its flight and impact do not model: [{}]",
            w.we(launcher).name(),
            data.name,
            data.unmodelled_columns.join(", ")
        );
    }
}

pub fn line_offset(
    w: &mut BattleWorld,
    launcher: EntityRef,
    t: &mut TargetingState,
    target: Option<EntityRef>,
    degrees: i32,
) -> [i32; 2] {
    let own = &w.we(launcher).view;
    let (ox, oy, dir_x, dir_y) = (own.x, own.y, own.dir_x, own.dir_y);
    let Some(target) = target else {
        let mut ahead = [dir_x, dir_y];
        fixed_math::normalize(&mut ahead, w.we(launcher).data.range);
        t.last_reference_x = ox + ahead[0];
        t.last_reference_y = oy + ahead[1];
        let mut vec = [dir_x, dir_y];
        fixed_math::rotate1024(&mut vec, degrees);
        return [ox - t.last_reference_x + vec[0], oy - t.last_reference_y + vec[1]];
    };
    let aimed = &w.we(target).view;
    let (ax, ay) = (aimed.x, aimed.y);
    let mut vec = [ax - ox, ay - oy];
    fixed_math::rotate1024(&mut vec, degrees);
    [vec[0] + ox - ax, vec[1] + oy - ay]
}

#[allow(clippy::too_many_arguments)]
pub fn launch_one(
    w: &mut BattleWorld,
    projectile: EntityRef,
    launcher: EntityRef,
    unit: &Arc<UnitData>,
    target: Option<EntityRef>,
    hx: i32,
    hy: i32,
    angle_base: i32,
    _fan: i32,
) {
    let l = w.we(launcher);
    let view = &l.view;
    let ox = view.x;
    let oy = view.y;
    let radius = l.projectile_start_radius();
    let mut dx = hx - ox;
    let mut dy = hy - oy;
    if unit.multiple_projectiles >= 1
        && let Some(target) = target
        && w.proj(projectile).data.check_collisions
    {
        dx = w.we(target).view.x - ox;
        dy = w.we(target).view.y - oy;
    }
    let length = fixed_math::isqrt(dx * dx + dy * dy);
    if length != 0 {
        dx = fixed_math::div(dx * radius, length);
        dy = fixed_math::div(dy * radius, length);
    }
    if angle_base != 0 {
        let a = if angle_base < 0 { -dy } else { dy };
        let b = if angle_base >= 0 { -dx } else { dx };
        dx += half_toward_zero(a);
        dy += half_toward_zero(b);
    }
    let l = w.we(launcher);
    let view = &l.view;
    let mut y_offset = unit.projectile_y_offset;
    // Gotcha: raw side, not team: side 2's king shoots with -400 (194047 tick 700, 200230 tick 1234).
    if view.side != 0 {
        y_offset = -y_offset;
    }
    let sx = ox + dx;
    let sy = y_offset + dy + oy;
    let sz = l.projectile_start_z() + view.z + view.height_offset;
    pe::launch(w, projectile, launcher, target, sx, sy, sz, hx, hy);
}

pub fn half_toward_zero(value: i32) -> i32 {
    (value + if value < 0 { 1 } else { 0 }) >> 1
}
