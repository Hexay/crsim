//! The static cell map of an arena: one flag word per 500-unit cell, row-major, rows from the top,
//! masked to the low seven routing bits (road id 0-1, not placeable 4, water 5, blocked 6).

use std::sync::OnceLock;

use super::{lane_assignment, tile_map_loader};

pub const CELL_UNITS: i32 = 500;
pub const ROUTING_BITS_MASK: i32 = 0x7f;
pub const ROAD_ID_MASK: i32 = 0x3;
pub const NOT_PLACEABLE_BIT: i32 = 1 << 4;
pub const WATER_BIT: i32 = 1 << 5;
pub const BLOCKED_BIT: i32 = 1 << 6;

const STANDARD_1V1_RESOURCE: &str = "/arena/standard_1v1_cells.txt";
const TEAM_2V2_RESOURCE: &str = "/arena/team_2v2_cells.txt";
const TOUCHDOWN_RESOURCE: &str = "/arena/touchdown_cells.txt";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TileMap {
    width: i32,
    height: i32,
    bits: Vec<i32>,
    road_cells: Vec<i32>,
}

impl TileMap {
    /// Panics on an empty map or a wrong value count.
    pub fn new(width: i32, height: i32, raw_values: &[i32]) -> Self {
        assert!(
            width > 0 && height > 0,
            "Tile map must be at least 1x1, got {width}x{height}"
        );
        let expected = width * height;
        assert!(
            usize::try_from(expected).is_ok_and(|n| n == raw_values.len()),
            "Expected {expected} cell values, got {}",
            raw_values.len()
        );
        let bits: Vec<i32> = raw_values.iter().map(|v| v & ROUTING_BITS_MASK).collect();
        let road_cells = lane_assignment::road_cells(width, height, |col, row| {
            bits[(row * width + col) as usize]
        });
        TileMap {
            width,
            height,
            bits,
            road_cells,
        }
    }

    /// The road cells in the lane search's order, three entries a cell (column, row, road id); see
    /// `lane_assignment::road_cells`.
    pub fn road_cells(&self) -> &[i32] {
        &self.road_cells
    }

    /// The standard 1v1 arena, 36 by 64 cells, loaded once.
    pub fn standard_1v1() -> &'static TileMap {
        static STANDARD: OnceLock<TileMap> = OnceLock::new();
        STANDARD.get_or_init(|| tile_map_loader::load(STANDARD_1V1_RESOURCE))
    }

    // Native-derived.
    /// The 2v2 (TvT) arena, `tilemaps/tilemap_2v2.csv`, 36 by 64 cells, loaded once.
    pub fn team_2v2() -> &'static TileMap {
        static TEAM: OnceLock<TileMap> = OnceLock::new();
        TEAM.get_or_init(|| tile_map_loader::load(TEAM_2V2_RESOURCE))
    }

    // Native-derived.
    /// The 1v1 Touchdown arena, `tilemaps/tilemap_touchdown.csv`: 36 by 64 empty cells, loaded once.
    pub fn touchdown() -> &'static TileMap {
        static TOUCHDOWN: OnceLock<TileMap> = OnceLock::new();
        TOUCHDOWN.get_or_init(|| tile_map_loader::load(TOUCHDOWN_RESOURCE))
    }

    pub fn width(&self) -> i32 {
        self.width
    }

    pub fn height(&self) -> i32 {
        self.height
    }

    pub fn width_units(&self) -> i32 {
        self.width * CELL_UNITS
    }

    pub fn height_units(&self) -> i32 {
        self.height * CELL_UNITS
    }

    /// Panics outside the map.
    pub fn bits(&self, col: i32, row: i32) -> i32 {
        assert!(
            self.contains(col, row),
            "Cell ({col}, {row}) is outside the map"
        );
        self.bits[usize::try_from(row * self.width + col).expect("cell inside the map")]
    }

    pub fn contains(&self, col: i32, row: i32) -> bool {
        col >= 0 && row >= 0 && col < self.width && row < self.height
    }

    pub fn index(&self, col: i32, row: i32) -> i32 {
        row * self.width + col
    }

    pub fn col(&self, index: i32) -> i32 {
        index % self.width
    }

    pub fn row(&self, index: i32) -> i32 {
        index / self.width
    }

    pub fn road_id(&self, col: i32, row: i32) -> i32 {
        self.bits(col, row) & ROAD_ID_MASK
    }

    pub fn is_water(&self, col: i32, row: i32) -> bool {
        (self.bits(col, row) & WATER_BIT) != 0
    }

    pub fn is_not_placeable(&self, col: i32, row: i32) -> bool {
        (self.bits(col, row) & NOT_PLACEABLE_BIT) != 0
    }

    pub fn is_blocked(&self, col: i32, row: i32) -> bool {
        (self.bits(col, row) & BLOCKED_BIT) != 0
    }
}