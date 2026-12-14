//! Per-match routing state of one arena: the static cell map plus the building cost overlay, two
//! row-major buffers (`current` this tick, `previous` the tick before), per-side hash/change flags.

use std::sync::Arc;

use super::route_search::Buffers;
use super::tile_map::TileMap;

const SIDES: usize = 2;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellGrid {
    pub tile_map: Arc<TileMap>,
    pub width: i32,
    pub height: i32,
    pub dynamic_occlusions_enabled: bool,
    pub building_cost: i32,
    pub current: Vec<i32>,
    pub previous: Vec<i32>,
    pub hash: [i32; SIDES],
    pub changed: [i32; SIDES],
    pub change_flags: [i32; SIDES],
    pub footprints: Vec<i32>,
    /// Reset by the overlay builder, incremented by nothing on the build path.
    pub footprint_counter: i32,
    pub active: i32,
    /// Shared by every search of the battle, one at a time; cleared by each search.
    pub search_buffers: Buffers,
}

impl CellGrid {
    pub fn new(tile_map: Arc<TileMap>, dynamic_occlusions: bool, building_cost: i32) -> Self {
        let width = tile_map.width();
        let height = tile_map.height();
        let cells = (width * height) as usize;
        CellGrid {
            tile_map,
            width,
            height,
            dynamic_occlusions_enabled: dynamic_occlusions,
            building_cost,
            current: vec![0; cells],
            previous: vec![0; cells],
            hash: [0; SIDES],
            changed: [0; SIDES],
            change_flags: [0; SIDES],
            footprints: Vec::new(),
            footprint_counter: 0,
            active: 0,
            search_buffers: Buffers::new(),
        }
    }

    pub fn dynamic_enabled(&self) -> i32 {
        if self.dynamic_occlusions_enabled {
            1
        } else {
            0
        }
    }

    pub fn tiles(&self, col: i32, row: i32) -> i32 {
        self.tile_map.bits(col, row)
    }

    pub fn water(&self, col: i32, row: i32) -> i32 {
        (self.tile_map.bits(col, row) >> 5) & 1
    }

    pub fn index(&self, col: i32, row: i32) -> i32 {
        row * self.width + col
    }

    /// End-of-tick rotation: `current` becomes `previous`, the older buffer comes back zeroed.
    pub fn swap(&mut self) {
        std::mem::swap(&mut self.current, &mut self.previous);
        self.current.fill(0);
    }
}
