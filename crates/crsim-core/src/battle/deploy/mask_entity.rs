//! What the deploy mask reads of one arena entity.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MaskEntity {
    pub alive: bool,
    pub side: i32,
    pub x: i32,
    pub y: i32,
    pub summoner_tower: bool,
    pub summoner: bool,
    pub building: bool,
    pub no_deploy_size_w: i32,
    pub no_deploy_size_h: i32,
    pub footprint: i32,
    /// libg 0x10bafd0 minus 0x10bb050: DummyKingTower or DummyKingTowerAnarchy (not DummyKingTower2).
    pub unboxed_dummy_king: bool,
}

// Native-derived.
/// The rows whose footprint the mask leaves open (libg globals +0xee0, +0xef0; mask 0x12c97b0).
pub const UNBOXED_DUMMY_KINGS: [&str; 2] = ["DummyKingTower", "DummyKingTowerAnarchy"];

impl MaskEntity {
    pub fn team(&self) -> i32 {
        if self.side == 100 { 2 } else { self.side & 1 }
    }
}
