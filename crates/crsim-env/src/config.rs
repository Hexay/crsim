//! How battles are played, and one side's tower troop and levels at reset.

use crsim_core::battle::unit::standard1v1_battle::{DEFAULT_LEVEL, PRINCESS_TOWERS, Towers};

use crate::schema::{self, DECK_SIZE};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnvConfig {
    pub decision_ticks: i32,
    pub level: i32,
    pub tower_level: i32,
    pub max_ticks: i32,
    pub fault_bundles: Option<String>,
    pub mask_version: i32,
    pub arena: Option<String>,
}

impl Default for EnvConfig {
    fn default() -> Self {
        EnvConfig {
            decision_ticks: 5,
            level: DEFAULT_LEVEL,
            tower_level: DEFAULT_LEVEL,
            max_ticks: 0,
            fault_bundles: None,
            mask_version: schema::MASK_VERSION,
            arena: None,
        }
    }
}

impl EnvConfig {
    /// The record's compact constructor checks.
    pub fn checked(self) -> Result<Self, String> {
        if self.decision_ticks < 1 {
            return Err(format!("a decision is at least one tick, got {}", self.decision_ticks));
        }
        if self.level < 1 || self.tower_level < 1 {
            return Err("levels are counted from 1".to_owned());
        }
        if self.max_ticks < 0 {
            return Err(format!("a negative tick limit: {}", self.max_ticks));
        }
        if self.fault_bundles.as_deref().is_some_and(|f| f.trim().is_empty()) {
            return Err("a fault bundle folder is a path, or null for none".to_owned());
        }
        if self.arena.as_deref().is_some_and(|a| a.trim().is_empty()) {
            return Err("an arena is a row name, or null for none".to_owned());
        }
        if self.mask_version != schema::MASK_ALL_TILES && self.mask_version != schema::MASK_LANDING_TILES {
            return Err(format!(
                "a mask version is {} or {}, got {}",
                schema::MASK_ALL_TILES,
                schema::MASK_LANDING_TILES,
                self.mask_version
            ));
        }
        Ok(self)
    }

    pub fn with_decision_ticks(mut self, ticks: i32) -> Self {
        self.decision_ticks = ticks;
        self
    }

    pub fn with_mask_version(mut self, version: i32) -> Self {
        self.mask_version = version;
        self
    }

    pub fn without_fault_bundles(mut self) -> Self {
        self.fault_bundles = None;
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SideSetup {
    pub towers: String,
    pub king_level: i32,
    pub tower_level: i32,
    pub card_levels: Vec<i32>,
}

impl SideSetup {
    pub fn standard(config: &EnvConfig) -> Self {
        SideSetup {
            towers: PRINCESS_TOWERS.to_owned(),
            king_level: config.tower_level,
            tower_level: config.tower_level,
            card_levels: vec![config.level; DECK_SIZE as usize],
        }
    }

    pub fn battle_towers(&self, spawn_group: String) -> Towers {
        Towers { spawn_group, king_level: self.king_level, level: self.tower_level }
    }
}
