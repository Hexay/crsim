//! The four geometric acceptance tests of a spatial query, in 32-bit arithmetic: the squares wrap
//! and two of them are compared as unsigned words.

use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::math::fixed_math;

pub fn squared_distance_to_centre(w: &impl GridEntities, entity: EntityRef, x: i32, y: i32) -> i32 {
    let e = w.grid(entity);
    fixed_math::guarded_sum_of_squares(x - e.x, y - e.y)
}

/// `withinCircle(GridEntity, int, int, int)`.
pub fn within_circle(
    w: &impl GridEntities,
    entity: EntityRef,
    x: i32,
    y: i32,
    radius: i32,
) -> bool {
    let e = w.grid(entity);
    within_circle_at(e.x, e.y, e.collision_radius, x, y, radius)
}

/// `withinCircle(int ex, int ey, int er, int x, int y, int radius)`.
pub fn within_circle_at(ex: i32, ey: i32, er: i32, x: i32, y: i32, radius: i32) -> bool {
    let reach = er + radius;
    fixed_math::guarded_sum_of_squares(x - ex, y - ey) < reach.wrapping_mul(reach)
}

/// The upper bound is applied first, so a negative size answers relative to `low`.
pub(crate) fn clamped_offset(value: i32, low: i32, size: i32) -> i32 {
    let mut clamped = value.min(low + size);
    clamped = if clamped > low { clamped } else { low };
    clamped - value
}

/// `withinBox(GridEntity, int, int, int, int)`.
pub fn within_box(
    w: &impl GridEntities,
    entity: EntityRef,
    left: i32,
    top: i32,
    width: i32,
    height: i32,
) -> bool {
    let e = w.grid(entity);
    within_box_at(e.x, e.y, e.collision_radius, left, top, width, height)
}

/// `withinBox(int ex, int ey, int r, int left, int top, int width, int height)`.
pub fn within_box_at(
    ex: i32,
    ey: i32,
    r: i32,
    left: i32,
    top: i32,
    width: i32,
    height: i32,
) -> bool {
    let dx = clamped_offset(ex, left, width);
    if dx > r || dx < -r {
        return false;
    }
    let dy = clamped_offset(ey, top, height);
    if dy > r || dy < -r {
        return false;
    }
    (dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy)) as u32) < (r.wrapping_mul(r) as u32)
}

pub fn within_circle_shape(
    w: &impl GridEntities,
    entity: EntityRef,
    x: i32,
    y: i32,
    radius: i32,
) -> bool {
    let e = w.grid(entity);
    if !e.building {
        return within_circle(w, entity, x, y, radius);
    }
    let r = e.collision_radius;
    let dx = clamped_offset(x, e.x - r, 2 * r);
    if dx > radius || dx < -radius {
        return false;
    }
    let dy = clamped_offset(y, e.y - r, 2 * r);
    if dy > radius || dy < -radius {
        return false;
    }
    (dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy)) as u32)
        < (radius.wrapping_mul(radius) as u32)
}

/// The far sides are strict, the near sides are not.
pub fn box_overlap(
    w: &impl GridEntities,
    entity: EntityRef,
    x: i32,
    y: i32,
    radius: i32,
    half_height: i32,
) -> bool {
    let e = w.grid(entity);
    let r = e.collision_radius;
    let ex = e.x;
    let ey = e.y;
    if ex + r < x - radius {
        return false;
    }
    if ey + r < y - half_height {
        return false;
    }
    if ex - r >= x + radius {
        return false;
    }
    ey - r < y + half_height
}
