//! RollingProjectile's run, held by an ActionInstance as a `Run` variant.

use crate::battle::action::action_instance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::battle_action::Action;
use crate::battle::action::rolling_projectile::Columns;
use crate::battle::projectile::projectile_entity;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid::tile_map::CELL_UNITS;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::math::fixed_math;

pub const WALK_BACK: i32 = 100;

#[derive(Clone, Debug)]
pub struct RollingRun {
    pub columns: Columns,
    pub projectile: EntityRef,
    pub hit_ids: Vec<i32>,
    pub destination_x: i32,
    pub destination_y: i32,
    pub seen_deflections: i32,
    pub rolled_x: i32,
    pub rolled_y: i32,
}

impl RollingRun {
    pub fn new(w: &mut BattleWorld, row: ActionRef, projectile: EntityRef) -> Self {
        let columns = match w.tree(row.tree).get(row.id) {
            Action::RollingProjectile(a) => a.columns.clone(),
            _ => panic!("a RollingRun runs a RollingProjectile"),
        };
        let mut run = RollingRun {
            columns,
            projectile,
            hit_ids: Vec::new(),
            destination_x: 0,
            destination_y: 0,
            seen_deflections: 0,
            rolled_x: 0,
            rolled_y: 0,
        };
        w.roll_deflection_pass(projectile);
        let (dx, dy) = (run.columns.distance_x, run.columns.distance_y);
        destination(w, &mut run, dx, dy);
        run
    }
}

pub fn destination(w: &mut BattleWorld, run: &mut RollingRun, dx: i32, dy: i32) {
    let p = w.proj(run.projectile);
    let (x, y, side) = (p.x, p.y, p.side);
    let width = w.tile_map.width();
    let half = (width + if width < 0 { 1 } else { 0 }) >> 1;
    let mut tx = (if x / CELL_UNITS >= half { -dx } else { dx }) + x;
    let mut ty = (if (side & 1) != 0 { -dy } else { dy }) + y;
    let mut step = [tx - x, ty - y];
    let distance = fixed_math::normalize(&mut step, WALK_BACK);
    run.destination_x = x;
    run.destination_y = y;
    if distance < 0 {
        return;
    }
    let mut walked = 0;
    loop {
        if !w.roll_blocked(tx, ty) {
            run.destination_x = tx;
            run.destination_y = ty;
            return;
        }
        walked += WALK_BACK;
        tx -= step[0];
        ty -= step[1];
        if walked > distance {
            return;
        }
    }
}

impl RollingRun {
    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let deflections = w.proj(self.projectile).deflections;
        if deflections > self.seen_deflections {
            self.seen_deflections = deflections;
            let dx = self.columns.distance_x - self.rolled_x;
            let dy = self.columns.distance_y - self.rolled_y;
            destination(w, self, dx, dy);
        }
        hit_pass(w, self);
        let p = w.proj(self.projectile);
        let (x, y, z) = (p.x, p.y, p.z);
        let dx = self.destination_x - x;
        let dy = self.destination_y - y;
        // The distance left is the plain root of the wrapped sum, not the guarded one.
        let sum = dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy));
        let distance = if sum < 0 { 0 } else { fixed_math::isqrt(sum) };
        let id = w.base_id(self.projectile);
        if self.columns.speed < distance {
            let sx = self.columns.speed * dx / distance;
            let sy = self.columns.speed * dy / distance;
            w.proj_mut(self.projectile).move_to(x + sx, y + sy, z);
            self.rolled_x += sx;
            self.rolled_y += sy;
            let tick = w.tick();
            w.events.rolled(tick, id, false);
            w.roll_deflection_pass(self.projectile);
            return;
        }
        let z = w.proj(self.projectile).z;
        w.proj_mut(self.projectile)
            .move_to(self.destination_x, self.destination_y, z);
        hit_pass(w, self);
        // Released with no impact: it leaves at this tick's cleanup.
        projectile_entity::release(w, self.projectile);
        let tick = w.tick();
        w.events.rolled(tick, id, true);
        action_instance::finish(w, holder, serial);
    }
}

pub fn hit_pass(w: &mut BattleWorld, run: &mut RollingRun) {
    let filter = run.columns.target_filter.clone();
    for found in w.roll_query(run.projectile, run.columns.radius, &filter) {
        let id = w.base_id(found);
        if run.hit_ids.contains(&id) {
            continue;
        }
        run.hit_ids.push(id);
        let buff = run.columns.buff_on_hit.clone();
        w.roll_buff(run.projectile, found, &buff, run.columns.buff_time_ms);
    }
}
