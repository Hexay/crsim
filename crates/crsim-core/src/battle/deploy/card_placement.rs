//! A card play's placement: the searched point and each unit's offset, lane and start.

use std::sync::Arc;

use crate::battle::deploy::deploy_card::DeployCard;
use crate::battle::deploy::deploy_card::DeployCardListed;
use crate::battle::deploy::formation;
use crate::battle::deploy::initial_delay::InitialDelay;
use crate::battle::deploy::map_check;
use crate::battle::deploy::mask_entity::MaskEntity;
use crate::battle::deploy::placement_search;
use crate::battle::unit::unit_data::UnitData;
use crate::pathfinding::grid::lane_assignment;
use crate::pathfinding::grid::tile_map::TileMap;

pub const CREATION_INSET: i32 = 250;
pub const NO_POSITION: i32 = 0x17;

#[derive(Clone, Debug)]
pub struct Unit {
    pub index: i32,
    pub unit: Arc<UnitData>,
    pub dx: i32,
    pub dy: i32,
    pub x: i32,
    pub y: i32,
    pub lane: i32,
    pub start: Option<InitialDelay>,
}

impl Unit {
    pub fn tunnels(&self) -> bool {
        self.start.is_none()
    }
}

#[derive(Clone, Debug)]
pub struct CardPlacementResult {
    pub code: i32,
    pub x: i32,
    pub y: i32,
    /// `{lo, hi}`; None when absent.
    pub interval: Option<Vec<i32>>,
    pub origin_lane: i32,
    pub units: Vec<Unit>,
}

impl CardPlacementResult {
    pub fn placed(&self) -> bool {
        self.code == 0
    }

    fn unplaced(code: i32) -> Self {
        CardPlacementResult { code, x: 0, y: 0, interval: None, origin_lane: 0, units: Vec::new() }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn place(
    tile_map: &TileMap,
    card: &DeployCard,
    x: i32,
    y: i32,
    side: i32,
    entities: &[MaskEntity],
    symmetrical_snap: bool,
    lane_sequence: bool,
) -> CardPlacementResult {
    let code = map_check::check(tile_map, card, x, y);
    if code != map_check::OK {
        return CardPlacementResult::unplaced(code);
    }
    let Some(placed) = search(tile_map, card, x, y, side, entities, symmetrical_snap) else {
        return CardPlacementResult::unplaced(NO_POSITION);
    };
    let px = placed[0];
    let py = placed[1];
    let w = tile_map.width();
    let h = tile_map.height();
    if card.spell() {
        return CardPlacementResult { x: px, y: py, ..CardPlacementResult::unplaced(0) };
    }
    // The column is read from the mask built as if the card could not be placed on buildings.
    let off_buildings = DeployCard {
        can_place_on_buildings: false,
        deploy_start_y: 0,
        deploy_end_y: 0,
        ..card.clone()
    };
    let interval = column_interval(
        &placement_search::mask(tile_map, &off_buildings, side, entities),
        w >> 1,
        h >> 1,
        px,
        side,
        h,
    );
    let origin_lane = lane_assignment::lane(tile_map, px, py, -1, 0);
    let first_is_building = card.unit.as_ref().expect("NullPointer").building;
    let first = card.unit_at(0).expect("NullPointer").clone();
    let tunnels = first.spawn_pathfind_speed != 0;
    let groups = card.primary_count() + card.secondary_total();
    let mut units = Vec::new();
    for k in 0..card.total() {
        let unit = card.unit_at(k).expect("NullPointer").clone();
        let offset = if k < groups {
            let radius = if card.summon_radius != 0 {
                card.summon_radius
            } else if first.spawn_radius != 0 {
                first.spawn_radius
            } else {
                first.collision_radius
            };
            // The formation is handed the second count as the row sets it, with or without its unit.
            formation::offset(
                k,
                card.count,
                radius,
                card.summon_width,
                if (side & 1) == 0 { 1 } else { 0 },
                origin_lane,
                first.spawn_angle_shift,
                card.secondary_count,
                true,
                lane_sequence,
            )
        } else {
            list_offset(
                &card.listed[(k - groups) as usize],
                card.list_offsets_x_mirrored,
                card.list_mirror_by_half_only,
                side,
                px,
                w,
            )
        };
        let ux = px + offset[0];
        let mut uy = py + offset[1];
        if let Some(interval) = &interval
            && unit.flying_height <= 0
        {
            uy = if uy > interval[0] { uy.min(interval[1]) } else { interval[0] };
        }
        let cx = ux.max(CREATION_INSET).min(w * 500 - CREATION_INSET);
        let cy = uy.max(CREATION_INSET).min(h * 500 - CREATION_INSET);
        let mut lane =
            lane_assignment::lane(tile_map, cx, cy, px, if card.full_lane_deploy { 1 } else { 0 });
        if lane <= 0 {
            lane = origin_lane;
        }
        let start = if tunnels {
            None
        } else {
            Some(InitialDelay::select(
                k,
                card.count,
                first.deploy_time_ms,
                card.summon_deploy_delay_ms,
                card.summon_deploy_delay_second_ms,
                first_is_building,
                if k < groups { 0 } else { card.listed[(k - groups) as usize].delay_ms },
            ))
        };
        units.push(Unit { index: k, unit, dx: offset[0], dy: offset[1], x: cx, y: cy, lane, start });
    }
    CardPlacementResult { code: 0, x: px, y: py, interval, origin_lane, units }
}

pub fn search(
    tile_map: &TileMap,
    card: &DeployCard,
    x: i32,
    y: i32,
    side: i32,
    entities: &[MaskEntity],
    symmetrical_snap: bool,
) -> Option<Vec<i32>> {
    let mask = placement_search::mask(tile_map, card, side, entities);
    placement_search::find(tile_map, card, x, y, side, &mask, symmetrical_snap)
}

/// `by_half_only`: client 17.456 turns a mirrored list by the half alone, not the side
/// (17.456 libg 0x1168434 vs 16.635 0xf63048).
pub fn list_offset(
    listed: &DeployCardListed,
    mirrored: bool,
    by_half_only: bool,
    side: i32,
    x: i32,
    width_cells: i32,
) -> Vec<i32> {
    let bottom = (side & 1) == 0;
    let right = x >= width_cells * 250;
    let turn_x = if mirrored && by_half_only { right } else { bottom || mirrored && right };
    vec![
        if turn_x { -listed.offset_x } else { listed.offset_x },
        if bottom { -listed.offset_y } else { listed.offset_y },
    ]
}

/// `{lo, hi}`, None when absent.
pub fn column_interval(
    mask: &[bool],
    stride: i32,
    rows: i32,
    x: i32,
    side: i32,
    height_cells: i32,
) -> Option<Vec<i32>> {
    let col = (x / 500) >> 1;
    let odd = (side & 1) != 0;
    let mut lo = i32::MAX;
    let mut hi = i32::MIN;
    let mut found = false;
    for r in 0..rows {
        if mask[(r * stride + col) as usize] {
            lo = lo.min(r * 1000 + if odd { 500 } else { 0 });
            hi = hi.max(r * 1000 + if odd { 0 } else { 500 });
            found = true;
        }
    }
    if odd {
        lo -= 1;
    }
    if !found || hi - lo >= height_cells * 250 {
        return None;
    }
    Some(vec![lo, hi])
}
