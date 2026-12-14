//! Where an arc pull lands: the k-th of N ring slots round the centre, moved off a water or
//! blocked tile to the nearest allowed tile's centre (libg 0x118ef04).

#[cfg(test)]
mod tests;

use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_spawns::WARP_BLOCKED_CELL;
use crate::pathfinding::grid::tile_map::{CELL_UNITS, WATER_BIT};
use crate::pathfinding::math::fixed_math;

/// Tiles searched each way from the slot's tile (libg loops -5..=5).
const SEARCH_TILES: i32 = 5;

/// The k-th of `count` slots: angle k*360/count whole degrees from +x; a lone object takes the
/// centre itself (BKP1B).
pub fn ring_slot(x: i32, y: i32, radius: i32, k: i32, count: i32) -> (i32, i32) {
    if count == 1 {
        return (x, y);
    }
    let mut offset = [radius, 0];
    fixed_math::rotate1024(&mut offset, k * 360 / count);
    (x + offset[0], y + offset[1])
}

/// libg 0x16137c0: max(|dx|, |dy|) plus 53/128 of the smaller, an octagonal length.
pub fn octagonal_length(dx: i32, dy: i32) -> i32 {
    let (a, b) = (dx.wrapping_abs(), dy.wrapping_abs());
    let (lo, hi) = (a.min(b), a.max(b));
    hi + ((lo.wrapping_mul(53) as u32) >> 7) as i32
}

/// The slot as landed: clamped into the arena first (libg 0x1003930, audit5 U021764's off-edge slot),
/// then unchanged on an allowed tile; on an avoided tile with either avoidance on, the centre of the
/// nearest allowed tile.
pub fn landed(w: &BattleWorld, name: &str, x: i32, y: i32, avoid_water: bool, avoid_blocked: bool) -> (i32, i32) {
    let (x, y) = clamp_into_arena(w, x, y);
    if !avoid_water && !avoid_blocked {
        return (x, y);
    }
    if allowed(w, x / CELL_UNITS, y / CELL_UNITS, avoid_water, avoid_blocked) {
        return (x, y);
    }
    nearest_allowed(w, name, x, y, avoid_water, avoid_blocked)
}

/// libg 0x1003930: each coordinate to 0 when < 1, else at most the arena's last unit.
pub fn clamp_into_arena(w: &BattleWorld, x: i32, y: i32) -> (i32, i32) {
    let clamp = |v: i32, cells: i32| if v < 1 { 0 } else { v.min(cells * CELL_UNITS - 1) };
    (clamp(x, w.grid.width), clamp(y, w.grid.height))
}

fn allowed(w: &BattleWorld, col: i32, row: i32, avoid_water: bool, avoid_blocked: bool) -> bool {
    let t = w.grid.tiles(col, row);
    !(avoid_water && (t & WATER_BIT) != 0) && !(avoid_blocked && t == WARP_BLOCKED_CELL)
}

/// The centre of the first allowed tile with the smallest octagonal length, rows then columns
/// from -5 (absolute order, either team): libg keeps a later tile only when strictly nearer.
fn nearest_allowed(w: &BattleWorld, name: &str, x: i32, y: i32, avoid_water: bool, avoid_blocked: bool) -> (i32, i32) {
    let (col, row) = (x / CELL_UNITS, y / CELL_UNITS);
    let mut best: Option<(i32, i32, i32)> = None;
    for r in row - SEARCH_TILES..=row + SEARCH_TILES {
        for c in col - SEARCH_TILES..=col + SEARCH_TILES {
            if c < 0 || r < 0 || c >= w.grid.width || r >= w.grid.height || !allowed(w, c, r, avoid_water, avoid_blocked) {
                continue;
            }
            let (cx, cy) = (c * CELL_UNITS + CELL_UNITS / 2, r * CELL_UNITS + CELL_UNITS / 2);
            let d = octagonal_length(cx - x, cy - y);
            if best.is_none_or(|(b, _, _)| d < b) {
                best = Some((d, cx, cy));
            }
        }
    }
    match best {
        Some((_, bx, by)) => (bx, by),
        None => crate::refuse!("{name} finds no allowed tile near ({x}, {y}), not modelled"),
    }
}
