//! The map's test of a play's raw point: the four bounds, then the cell's bits.

use super::deploy_card::DeployCard;
use crate::pathfinding::grid::tile_map::TileMap;

pub const OK: i32 = 0;
const WATER: i32 = 0x20;
const NOT_PLACEABLE: i32 = 0x50;
const CODE_BASE: i32 = 0xe;

pub fn check(tile_map: &TileMap, card: &DeployCard, x: i32, y: i32) -> i32 {
    if card.unit.is_none() {
        return OK;
    }
    if x < -499 {
        return CODE_BASE + 1;
    }
    let row = y / 500;
    if row < 0 {
        return CODE_BASE + 2;
    }
    let col = x / 500;
    if col >= tile_map.width() {
        return CODE_BASE + 3;
    }
    if row >= tile_map.height() {
        return CODE_BASE + 4;
    }
    if cell_ok(tile_map, col, row, card) {
        OK
    } else {
        CODE_BASE + 5
    }
}

pub fn cell_ok(tile_map: &TileMap, col: i32, row: i32, card: &DeployCard) -> bool {
    let bits = tile_map.bits(col, row);
    if (bits & WATER) != 0 {
        return card.can_place_on_water;
    }
    (bits & NOT_PLACEABLE) == 0 || card.can_place_on_buildings
}
