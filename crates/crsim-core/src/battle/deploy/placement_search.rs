//! The legal landing point nearest a play.

use std::sync::Arc;

use crate::battle::deploy::deploy_card::DeployCard;
use crate::battle::deploy::deploy_mask;
use crate::battle::deploy::map_check;
use crate::battle::deploy::mask_entity::{MaskEntity, UNBOXED_DUMMY_KINGS};
use crate::battle::unit::unit_data::UnitData;
use crate::battle::unit::world_entity::team;
use crate::pathfinding::grid::tile_map::TileMap;

pub const RING_LIMIT: i32 = 30;

pub fn footprint(unit: &Arc<UnitData>) -> i32 {
    if unit.tile_size_override > 0 {
        return unit.tile_size_override;
    }
    (unit.collision_radius + 499) / 500 + 1
}

pub fn snap(unit: &Arc<UnitData>, v: i32) -> i32 {
    let t = v / 1000 * 1000;
    if unit.building && (footprint(unit) & 1) == 0 {
        return t;
    }
    t + 500
}

/// `{x, y}`, None for no legal point.
pub fn find(
    tile_map: &TileMap,
    card: &DeployCard,
    x: i32,
    y: i32,
    side: i32,
    mask: &[bool],
    symmetrical_snap: bool,
) -> Option<Vec<i32>> {
    let w = tile_map.width();
    let h = tile_map.height();
    let xmax = w * 500 - 1;
    let ymax = h * 500 - 1;
    let cx = if x > 0 { x.min(xmax) } else { 0 };
    let cy = if y > 0 { y.min(ymax) } else { 0 };
    let hw = w >> 1;
    let hh = h >> 1;
    let unit = card.placement_unit();
    let fp = search_footprint(card);
    let sx = snapped(card, cx);
    let sy = snapped(card, cy);
    let margin = card.deploy_w_tile_margin;

    let mut best = i64::from(i32::MAX);
    let mut bx = 0;
    let mut by = 0;
    let mut limit = RING_LIMIT;
    let mut r = 0;
    loop {
        let count = if r == 0 { 1 } else { 2 * r };
        for j in 0..count {
            for k in 0..(if r == 0 { 1 } else { 4 }) {
                let mut dx;
                let mut dy;
                if (k & 1) == 0 {
                    dx = j - r;
                    dy = -r;
                } else {
                    dx = -r;
                    dy = r - j;
                }
                if k > 1 {
                    dx = -dx;
                    dy = -dy;
                }
                let px = sx + dx * 1000;
                let py = sy + dy * 1000;
                if !legal(tile_map, card, mask, hw, hh, fp, margin, px, py) {
                    continue;
                }
                let d = squared_distance(px, py, cx, cy);
                if i64::from(d) < best {
                    best = i64::from(d);
                    bx = px;
                    by = py;
                    limit = 0;
                }
            }
        }
        if r >= limit {
            break;
        }
        r += 1;
    }
    if best == i64::from(i32::MAX) {
        return None;
    }
    if symmetrical_snap
        && let Some(unit) = unit
        && unit.flying_height <= 0
        && !unit.building
        && unit.spawn_pathfind_speed == 0
    {
        bx -= if cx < w * 250 { 1 } else { 0 };
        by -= side & 1;
    }
    Some(vec![bx, by])
}

pub fn character_snap(card: &DeployCard) -> bool {
    card.placement_unit().is_some() && !card.spell_as_deploy
}

pub fn search_footprint(card: &DeployCard) -> i32 {
    match card.placement_unit() {
        Some(unit) if character_snap(card) && unit.building => footprint(unit),
        _ => 1,
    }
}

pub fn snapped(card: &DeployCard, v: i32) -> i32 {
    match card.placement_unit() {
        Some(unit) if character_snap(card) => snap(unit, v),
        _ => v / 1000 * 1000 + 500,
    }
}

pub fn landing_tiles(tile_map: &TileMap, card: &DeployCard, mask: &[bool]) -> Vec<bool> {
    let hw = tile_map.width() >> 1;
    let hh = tile_map.height() >> 1;
    let fp = search_footprint(card);
    let margin = card.deploy_w_tile_margin;
    let mut lands = vec![false; (hw * hh) as usize];
    for row in 0..hh {
        let sy = snapped(card, row * 1000 + 500);
        for col in 0..hw {
            let sx = snapped(card, col * 1000 + 500);
            lands[(row * hw + col) as usize] =
                legal(tile_map, card, mask, hw, hh, fp, margin, sx, sy);
        }
    }
    lands
}

#[allow(clippy::too_many_arguments)]
pub fn legal(
    tile_map: &TileMap,
    card: &DeployCard,
    mask: &[bool],
    hw: i32,
    hh: i32,
    fp: i32,
    margin: i32,
    px: i32,
    py: i32,
) -> bool {
    let half = 500 * fp;
    let xlo = (px - half) / 1000;
    let xhi = (px + half) / 1000;
    let ylo = (py - half) / 1000;
    let yhi = (py + half) / 1000;
    if xlo >= xhi {
        return true;
    }
    let available = hh.max(ylo) - ylo;
    for col in xlo..xhi {
        if ylo >= yhi {
            continue;
        }
        if col < margin || col >= hw - margin {
            return false;
        }
        if py - half < -999 {
            return false;
        }
        let mut left = available;
        for row in ylo..yhi {
            if left == 0 {
                return false;
            }
            // Gotcha: a negative row is an out-of-bounds index and panics on purpose.
            if !mask[usize::try_from(row * hw + col).expect("IndexOutOfBounds")] {
                return false;
            }
            for d in [[0, 0], [1, 0], [0, 1], [1, 1]] {
                if !map_check::cell_ok(tile_map, 2 * col + d[0], 2 * row + d[1], card) {
                    return false;
                }
            }
            left -= 1;
        }
    }
    true
}

pub fn squared_distance(ax: i32, ay: i32, bx: i32, by: i32) -> i32 {
    let dx = bx - ax;
    let dy = by - ay;
    if !(-46340..=46340).contains(&dx) || !(-46340..=46340).contains(&dy) {
        return i32::MAX;
    }
    let a = dx * dx;
    let b = dy * dy;
    if b < i32::MAX - a { a + b } else { i32::MAX }
}

pub fn mask_entity(data: &Arc<UnitData>, side: i32, x: i32, y: i32, alive: bool) -> MaskEntity {
    MaskEntity {
        alive,
        side,
        x,
        y,
        summoner_tower: data.summoner_tower,
        summoner: data.king,
        building: data.building,
        no_deploy_size_w: data.no_deploy_size_w,
        no_deploy_size_h: data.no_deploy_size_h,
        footprint: footprint(data),
        unboxed_dummy_king: UNBOXED_DUMMY_KINGS.contains(&data.name.as_str()),
    }
}

pub fn mask(tile_map: &TileMap, card: &DeployCard, side: i32, list: &[MaskEntity]) -> Vec<bool> {
    // Touchdown (libg 0x12c4940): its map is the mode's, and a limited card loses the enemy side.
    let touchdown = card.touchdown_limited_deploy && std::ptr::eq(tile_map, TileMap::touchdown());
    deploy_mask::build(
        tile_map.width() >> 1,
        tile_map.height() >> 1,
        list,
        // Gotcha: by team, not raw side: the raw form diverges at 194047 t183, 202219 t184.
        team(side) == 0,
        card.can_deploy_on_enemy_side && !touchdown,
        card.can_place_on_buildings,
        touchdown,
        card.full_lane_deploy,
        card.deploy_start_y,
        card.deploy_end_y,
    )
}
