//! The cells a side may deploy on.

use crate::battle::deploy::mask_entity::MaskEntity;

#[allow(clippy::too_many_arguments)]
pub fn build(
    stride: i32,
    rows: i32,
    entities: &[MaskEntity],
    own_team0: bool,
    enemy_ok: bool,
    on_buildings: bool,
    touchdown: bool,
    full_lane: bool,
    start_y: i32,
    end_y: i32,
) -> Vec<bool> {
    // Gotcha: the mask is per team, so 2v2's four players share two masks; the mirrored partner
    // towers enter through `entities`.
    let mut grid = vec![true; (stride * rows).max(0) as usize];
    row_limits(&mut grid, stride, rows, start_y, end_y);
    for e in entities {
        if let Some(b) = deploy_box(e, own_team0, enemy_ok, on_buildings, touchdown, start_y, end_y)
        {
            mark_box(&mut grid, stride, rows, e.x, e.y, b[0], b[1], b[2] != 0);
        }
    }
    if full_lane {
        for r in 0..rows {
            let mut whole = true;
            for c in 0..stride {
                whole &= grid[(r * stride + c) as usize];
            }
            if !whole {
                fill_row(&mut grid, stride, r);
            }
        }
    }
    grid
}

fn fill_row(grid: &mut [bool], stride: i32, r: i32) {
    grid[(r * stride) as usize..((r + 1) * stride) as usize].fill(false);
}

pub fn row_limits(grid: &mut [bool], stride: i32, rows: i32, start_y: i32, end_y: i32) {
    if end_y == start_y {
        return;
    }
    if start_y >= 1 && stride >= 1 {
        for r in 0..start_y.min(rows) {
            fill_row(grid, stride, r);
        }
    }
    let first = if end_y == 0 { rows } else { end_y };
    if rows - first > 0 && stride >= 1 {
        for r in first..rows {
            fill_row(grid, stride, r);
        }
    }
}

pub fn reads(e: &MaskEntity) -> bool {
    e.alive && (e.building || e.summoner)
}

/// `{width, height, open}`, None when absent.
pub fn deploy_box(
    e: &MaskEntity,
    own_team0: bool,
    enemy_ok: bool,
    on_buildings: bool,
    touchdown: bool,
    start_y: i32,
    end_y: i32,
) -> Option<[i32; 3]> {
    if !reads(e) {
        return None;
    }
    let same_rows = start_y == end_y;
    let enemy = (e.team() == 0) != own_team0;
    if on_buildings {
        let to_box =
            if e.summoner { same_rows && enemy } else { same_rows && enemy && e.summoner_tower };
        if to_box && !enemy_ok {
            return Some(no_deploy_box(e, touchdown));
        }
        if e.building || e.no_deploy_size_w > 0 {
            return None;
        }
    }
    if same_rows && enemy && e.no_deploy_size_w >= 1 && !enemy_ok {
        return Some(no_deploy_box(e, touchdown));
    }
    if e.unboxed_dummy_king {
        return None;
    }
    Some([e.footprint, e.footprint, 0])
}

pub fn no_deploy_box(e: &MaskEntity, touchdown: bool) -> [i32; 3] {
    let h = if touchdown { e.no_deploy_size_h - 12 } else { e.no_deploy_size_h };
    [e.no_deploy_size_w, h, 0]
}

#[allow(clippy::too_many_arguments)]
pub fn mark_box(
    grid: &mut [bool],
    stride: i32,
    rows: i32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    value: bool,
) {
    if w == 0 {
        return;
    }
    let r0 = (y - 500 * h) / 1000;
    let r1 = (y + 500 * h) / 1000;
    let c0 = (x - 500 * w) / 1000;
    let c1 = (x + 500 * w) / 1000;
    if r0 >= r1 || c0 >= c1 {
        return;
    }
    for r in r0..r1 {
        if r < 0 || r >= rows {
            continue;
        }
        for c in c0..c1 {
            if c >= 0 && c < stride {
                grid[(r * stride + c) as usize] = value;
            }
        }
    }
}
