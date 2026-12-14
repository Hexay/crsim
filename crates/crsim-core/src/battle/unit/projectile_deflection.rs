//! Deflecting area effects (the Monk's Deflect): indexed at the head of the tick, asked by a
//! flying projectile's passes, and the deflection itself. A world-level component
//! (`BattleWorld.deflection`). Split: projectile_deflection/deflect.rs holds the
//! refusals, the deflection, the turn and the gates' searches).

mod deflect;
pub use deflect::*;

use crate::battle::projectile::projectile_data::ProjectileData;
use crate::battle::projectile::projectile_entity;
use crate::battle::spawn::spawn_host;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::index::shape_tests;
use crate::pathfinding::index::spatial_index::BUCKET_SHIFT;
use crate::pathfinding::math::fixed_math;

pub const DOUBLE_DEFLECT_SPELL_MIN_DISTANCE: &str = "DOUBLEDEFLECT_SPELL_MIN_DISTANCE";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IndexedDeflector {
    pub deflector: EntityRef,
    pub x_low: i32,
    pub x_high: i32,
    pub y_low: i32,
    pub y_high: i32,
}

#[derive(Clone, Debug, Default)]
pub struct ProjectileDeflection {
    pub indexed_deflectors: Vec<IndexedDeflector>,
    /// Client 17.456: a cell pass skips a deflecting area whose life has run out, as
    /// `deflect_pass` always does (`BattleWorld::cell_pass`).
    pub cell_pass_skips_expired: bool,
}

/// The projectile turns of `deflect`, closed over their captures. Gotcha: `AtEntity` reads the
/// entity's position when the turn runs, not when it is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    /// `p.deflectAt(parent, p.x + p.startX - p.aimX, p.y + p.startY - p.aimY)` :716
    Rolling { parent: EntityRef },
    /// `p.deflectAt(parent, startX, startY)`, the start read before the turn :725
    AtPoint { parent: EntityRef, x: i32, y: i32 },
    /// `p.deflectAt(parent, at.x, at.y)` for a tower's view or the area source :728, :730
    AtEntity { parent: EntityRef, at: EntityRef },
    /// `p.deflect(parent, backAt)` :739
    Back { parent: EntityRef, back_at: EntityRef },
}

pub fn apply_turn(w: &mut BattleWorld, turn: Turn, projectile: EntityRef) {
    match turn {
        Turn::Rolling { parent } => {
            let p = w.proj(projectile);
            let (x, y) = (p.x + p.start_x - p.aim_x, p.y + p.start_y - p.aim_y);
            projectile_entity::deflect_at(w, projectile, parent, x, y);
        }
        Turn::AtPoint { parent, x, y } => projectile_entity::deflect_at(w, projectile, parent, x, y),
        Turn::AtEntity { parent, at } => {
            let (x, y) = match w.slot(at) {
                Slot::AreaEffect(a) => (a.x, a.y),
                _ => (w.we(at).view.x, w.we(at).view.y),
            };
            projectile_entity::deflect_at(w, projectile, parent, x, y);
        }
        Turn::Back { parent, back_at } => projectile_entity::deflect(w, projectile, parent, back_at),
    }
}

impl ProjectileDeflection {
    pub fn clear(&mut self) {
        self.indexed_deflectors.clear();
    }
}

pub fn index_deflectors(w: &mut BattleWorld, snapshot: &[EntityRef]) {
    w.deflection.indexed_deflectors.clear();
    for &entity in snapshot {
        if let Some(area_effect) = w.as_aoe(entity)
            && area_effect.data.deflects_projectiles
        {
            let radius = area_effect.deflect_radius();
            if radius < 1 {
                continue;
            }
            let ax = area_effect.x;
            let ay = area_effect.y;
            w.deflection.indexed_deflectors.push(IndexedDeflector {
                deflector: entity,
                x_low: (ax - radius) >> BUCKET_SHIFT,
                x_high: (ax + radius) >> BUCKET_SHIFT,
                y_low: (ay - radius) >> BUCKET_SHIFT,
                y_high: (ay + radius) >> BUCKET_SHIFT,
            });
        }
    }
}

pub fn listed_deflectors(w: &BattleWorld, x: i32, y: i32, radius: i32, half_height: i32) -> Vec<EntityRef> {
    let mut out = Vec::new();
    let x_low = (x - radius) >> BUCKET_SHIFT;
    let x_high = (x + radius) >> BUCKET_SHIFT;
    let y_low = (y - radius) >> BUCKET_SHIFT;
    let y_high = (y + radius) >> BUCKET_SHIFT;
    if x_low > x_high || y_low > y_high {
        return out;
    }
    for indexed in &w.deflection.indexed_deflectors {
        let from_x = x_low.max(indexed.x_low).max(0);
        let to_x = x_high.min(indexed.x_high).min(w.index.width() - 1);
        let from_y = y_low.max(indexed.y_low).max(0);
        let to_y = y_high.min(indexed.y_high).min(w.index.high() - 1);
        if from_x > to_x || from_y > to_y {
            continue;
        }
        let deflector = w.aoe(indexed.deflector);
        let ex = deflector.x;
        let ey = deflector.y;
        let er = deflector.deflect_radius();
        let inside = if half_height != 0 {
            shape_tests::within_box_at(ex, ey, er, x - radius, y - half_height, 2 * radius, 2 * half_height)
        } else {
            shape_tests::within_circle_at(ex, ey, er, x, y, radius)
        };
        if inside {
            out.push(indexed.deflector);
        }
    }
    out
}

pub fn arrival_pass(w: &mut BattleWorld, projectile: EntityRef) -> bool {
    let p = w.proj(projectile);
    let ring_points = p.chain.is_some_and(|c| w.projectile_chains[c.0 as usize].ring_points);
    if (p.data.deflect_behaviour & ProjectileData::CHECK_ONLY_TARGET_POSITION) != 0
        && p.deflections == 0
        && ring_points
    {
        let (x, y, z) = (p.ring_x, p.ring_y, p.aim_z);
        return deflect_pass(w, projectile, x, y, z);
    }
    let (x, y, z) = (p.aim_x, p.aim_y, p.aim_z);
    deflect_pass(w, projectile, x, y, z)
}

pub fn deflect_pass(w: &mut BattleWorld, projectile: EntityRef, x: i32, y: i32, z: i32) -> bool {
    let deflectors = deflectors(w);
    if deflectors.is_empty() {
        return false;
    }
    let p = w.proj(projectile);
    let data = p.data.clone();
    if (data.deflect_behaviour & ProjectileData::NO_DEFLECT) != 0 {
        return false;
    }
    let rx = if data.deflect_radius >= 1 { data.deflect_radius } else { data.projectile_radius };
    let ry = if data.deflect_radius >= 1 { 0 } else { data.projectile_radius_y };
    let mut gate = None;
    if (data.deflect_behaviour & ProjectileData::CHECK_ONLY_TARGET_POSITION) != 0 && p.deflections == 0 {
        match p.chain {
            Some(chain) if !p.is_grouped() => {
                let c = &w.projectile_chains[chain.0 as usize];
                gate = Some((c.x, c.y, c.radius));
            }
            _ => crate::refuse!(
                "{} ({}) flies by a deflecting area effect, measured at its target's point without a chain's circle, which is not modelled",
                p.name(),
                data.name
            ),
        }
    }
    let height = if (data.deflect_behaviour & ProjectileData::IGNORE_HEIGHT) != 0 { 0 } else { z };
    for deflector in deflectors {
        let a = w.aoe(deflector);
        if a.countdown < 0 {
            continue;
        }
        if touches(w, deflector, x, y, height, rx, ry)
            && gate.is_none_or(|(gx, gy, gr)| {
                shape_tests::within_circle_at(a.x, a.y, a.deflect_radius(), gx, gy, gr)
            })
        {
            refuse_at_aim(w, deflector, projectile);
            if deflect(w, deflector, projectile) {
                return true;
            }
        }
    }
    false
}

pub fn touches(w: &BattleWorld, deflector: EntityRef, x: i32, y: i32, z: i32, rx: i32, ry: i32) -> bool {
    let a = w.aoe(deflector);
    let radius = a.deflect_radius();
    if ry <= 0 {
        let reach = radius + rx;
        let squared = fixed_math::guarded_sum_of_squares3(
            fixed_math::s32(i64::from(x) - i64::from(a.x)),
            fixed_math::s32(i64::from(y) - i64::from(a.y)),
            z,
        );
        return squared < reach.wrapping_mul(reach);
    }
    let dx = nearest_offset(a.x, x, rx);
    if dx > radius || dx < -radius {
        return false;
    }
    let dy = nearest_offset(a.y, y, ry);
    if dy > radius || dy < -radius {
        return false;
    }
    let dz = nearest_offset(0, z, rx);
    if dz > radius || dz < -radius {
        return false;
    }
    dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy)).wrapping_add(dz.wrapping_mul(dz))
        < radius.wrapping_mul(radius)
}

pub fn nearest_offset(centre: i32, at: i32, half: i32) -> i32 {
    let mut nearest = if centre < at + half { centre } else { at + half };
    nearest = if centre > at - half { nearest } else { at - half };
    nearest - centre
}

pub fn refuse_at_aim(w: &BattleWorld, deflector: EntityRef, projectile: EntityRef) {
    let p = w.proj(projectile);
    if p.data.pingpong_visual_time_ms >= 1
        && p.deflections == 0
        && !p.released
        && (w.aoe(deflector).side & 1) != (p.side & 1)
    {
        crate::refuse!(
            "{} ({}) is a pingpong projectile deflected at its aim on its arrival, by {}, not modelled",
            p.name(),
            p.data.name,
            spawn_host::name(w, deflector)
        );
    }
}

pub fn deflectors(w: &BattleWorld) -> Vec<EntityRef> {
    let mut out = Vec::new();
    for &entity in w.holder.entities() {
        if let Some(area_effect) = w.as_aoe(entity)
            && area_effect.data.deflects_projectiles
        {
            out.push(entity);
        }
    }
    out
}

pub fn spell_like(data: &ProjectileData) -> bool {
    let behaviour = data.deflect_behaviour & !ProjectileData::CHECK_ONLY_TARGET_POSITION;
    behaviour == ProjectileData::USE_SPELLS_TOWER_DAMAGE_MUL
        && data.projectile_radius == 0
        && data.projectile_radius_y == 0
}

pub fn rolling_body(data: &ProjectileData) -> bool {
    (data.deflect_behaviour & !ProjectileData::USE_SPELLS_TOWER_DAMAGE_MUL) == ProjectileData::INVERT_DIRECTION
        && data.homing_like()
        && data.pingpong_visual_time_ms < 1
        && data.deflect_radius == 0
}

pub fn piercing_body(data: &ProjectileData) -> bool {
    (data.deflect_behaviour & !ProjectileData::IGNORE_HEIGHT) == 0
        && data.homing_like()
        && data.pingpong_visual_time_ms < 1
        && !data.check_collisions
        && data.projectile_radius_y == 0
        && data.deflect_radius == 0
        && data.min_distance == 0
}
