//! The geometry of a query along a segment. Every int wraps (differences, dots, squares), squared
//! lengths are compared unsigned, and the divisions are 64-bit, truncating toward zero.

use crate::pathfinding::grid_entities::{EntityRef, GridEntities};

const THOUSANDTHS: i64 = 1000;

/// A building by its square, anything else by its circle.
pub fn within_segment(
    w: &impl GridEntities,
    entity: EntityRef,
    ax: i32,
    ay: i32,
    bx: i32,
    by: i32,
    width: i32,
) -> bool {
    let e = w.grid(entity);
    let x = e.x;
    let y = e.y;
    let r = e.collision_radius;
    if e.building {
        return box_near_segment(
            x.wrapping_sub(r),
            y.wrapping_sub(r),
            x.wrapping_add(r),
            y.wrapping_add(r),
            ax,
            ay,
            bx,
            by,
            width,
        );
    }
    circle_near_segment(x, y, r, ax, ay, bx, by, width)
}

/// Public for the integration tests.
#[allow(clippy::too_many_arguments)]
pub fn circle_near_segment(
    cx: i32,
    cy: i32,
    r: i32,
    ax: i32,
    ay: i32,
    bx: i32,
    by: i32,
    width: i32,
) -> bool {
    let dx = bx.wrapping_sub(ax);
    let dy = by.wrapping_sub(ay);
    let length_squared = dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy));
    let mut nx = ax;
    let mut ny = ay;
    if length_squared != 0 {
        let mut t = dx
            .wrapping_mul(cx.wrapping_sub(ax))
            .wrapping_add(dy.wrapping_mul(cy.wrapping_sub(ay)));
        // A signed clamp to the squared length, then to 0.
        if t >= length_squared {
            t = length_squared;
        }
        t = t.max(0);
        let length = i64::from(length_squared as u32);
        nx = ((i64::from(t) * i64::from(dx) / length) as i32).wrapping_add(ax);
        ny = ((i64::from(t) * i64::from(dy) / length) as i32).wrapping_add(ay);
    }
    let ey = cy.wrapping_sub(ny);
    let ex = cx.wrapping_sub(nx);
    let distance_squared = ey.wrapping_mul(ey).wrapping_add(ex.wrapping_mul(ex));
    let reach = width.wrapping_add(r).wrapping_mul(width.wrapping_add(r));
    (distance_squared as u32) <= (reach as u32)
}

/// Public for the integration tests.
#[allow(clippy::too_many_arguments)]
pub fn box_near_segment(
    left: i32,
    bottom: i32,
    right: i32,
    top: i32,
    ax: i32,
    ay: i32,
    bx: i32,
    by: i32,
    width: i32,
) -> bool {
    if !(ay > top) && !(ay < bottom) && !(ax < left) && !(ax > right) {
        return true;
    }
    if !(by > top) && !(by < bottom) && !(bx < left) && !(bx > right) {
        return true;
    }
    let dx = bx.wrapping_sub(ax);
    let dy = by.wrapping_sub(ay);
    let length_squared = dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy));
    // Past the far end the far end is kept.
    let mut px = bx;
    let mut py = by;
    if length_squared == 0 {
        px = ax;
        py = ay;
    } else {
        let mx = right.wrapping_add(left) / 2;
        let my = top.wrapping_add(bottom) / 2;
        let dot = dx
            .wrapping_mul(mx.wrapping_sub(ax))
            .wrapping_add(dy.wrapping_mul(my.wrapping_sub(ay)));
        let s = i64::from(dot) * THOUSANDTHS / i64::from(length_squared as u32);
        if s < 0 {
            px = ax;
            py = ay;
        } else if s <= THOUSANDTHS {
            px = ((s * i64::from(dx) / THOUSANDTHS) as i32).wrapping_add(ax);
            py = ((s * i64::from(dy) / THOUSANDTHS) as i32).wrapping_add(ay);
        }
    }
    let qx = if px > left {
        if px < right { px } else { right }
    } else {
        left
    };
    let qy = if py > bottom {
        if py < top { py } else { top }
    } else {
        bottom
    };
    let ox = px.wrapping_sub(qx);
    let oy = py.wrapping_sub(qy);
    let distance_squared = ox.wrapping_mul(ox).wrapping_add(oy.wrapping_mul(oy));
    (distance_squared as u32) <= (width.wrapping_mul(width) as u32)
}

/// The start below 0 thousandths, the end above 1000, else that many thousandths along, truncated.
pub fn nearest_point(ax: i32, ay: i32, bx: i32, by: i32, px: i32, py: i32) -> [i32; 2] {
    let dx = bx.wrapping_sub(ax);
    let dy = by.wrapping_sub(ay);
    let length_squared = dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy));
    if length_squared == 0 {
        return [ax, ay];
    }
    let dot = px
        .wrapping_sub(ax)
        .wrapping_mul(dx)
        .wrapping_add(py.wrapping_sub(ay).wrapping_mul(dy));
    let s = i64::from(dot) * THOUSANDTHS / i64::from(length_squared as u32);
    if s < 0 {
        return [ax, ay];
    }
    if s > THOUSANDTHS {
        return [bx, by];
    }
    [
        ((s * i64::from(dx) / THOUSANDTHS) as i32).wrapping_add(ax),
        ((s * i64::from(dy) / THOUSANDTHS) as i32).wrapping_add(ay),
    ]
}
