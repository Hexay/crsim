//! The balance values that scale the crown towers by level: per-level, at-cap and after-cap
//! percentages for king and princess damage and hit points, and the cap's level index.

use super::scaling_mode::ScalingMode;

/// `Default` is the all-zero record.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScalingGlobals {
    pub tower_scaling_start_exp_level: i32,
    pub damage_increase_percent_per_king_level: i32,
    pub damage_increase_percent_per_king_level_at_tournament_cap: i32,
    pub damage_increase_percent_per_king_level_after_tournament_cap: i32,
    pub hitpoint_increase_percent_per_king_level: i32,
    pub hitpoint_increase_percent_per_king_level_at_tournament_cap: i32,
    pub hitpoint_increase_percent_per_king_level_after_tournament_cap: i32,
    pub damage_increase_percent_per_tower_level: i32,
    pub damage_increase_percent_per_tower_level_at_tournament_cap: i32,
    pub damage_increase_percent_per_tower_level_after_tournament_cap: i32,
    pub hitpoint_increase_percent_per_tower_level: i32,
    pub hitpoint_increase_percent_per_tower_level_at_tournament_cap: i32,
    pub hitpoint_increase_percent_per_tower_level_after_tournament_cap: i32,
}

/// `ScalingGlobals.Percentages`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Percentages {
    pub per_level: i32,
    pub at_cap: i32,
    pub after_cap: i32,
}

const UNSCALED: Percentages = Percentages {
    per_level: 0,
    at_cap: 0,
    after_cap: 0,
};

const STANDARD: ScalingGlobals = ScalingGlobals {
    tower_scaling_start_exp_level: 9,
    damage_increase_percent_per_king_level: 8,
    damage_increase_percent_per_king_level_at_tournament_cap: 10,
    damage_increase_percent_per_king_level_after_tournament_cap: 10,
    hitpoint_increase_percent_per_king_level: 7,
    hitpoint_increase_percent_per_king_level_at_tournament_cap: 10,
    hitpoint_increase_percent_per_king_level_after_tournament_cap: 10,
    damage_increase_percent_per_tower_level: 8,
    damage_increase_percent_per_tower_level_at_tournament_cap: 10,
    damage_increase_percent_per_tower_level_after_tournament_cap: 10,
    hitpoint_increase_percent_per_tower_level: 8,
    hitpoint_increase_percent_per_tower_level_at_tournament_cap: 10,
    hitpoint_increase_percent_per_tower_level_after_tournament_cap: 10,
};

impl ScalingGlobals {
    pub const fn standard() -> ScalingGlobals {
        STANDARD
    }

    /// The card modes and `None` compound by nothing.
    pub fn percentages(&self, mode: ScalingMode) -> Percentages {
        match mode {
            ScalingMode::KingDamage => Percentages {
                per_level: self.damage_increase_percent_per_king_level,
                at_cap: self.damage_increase_percent_per_king_level_at_tournament_cap,
                after_cap: self.damage_increase_percent_per_king_level_after_tournament_cap,
            },
            ScalingMode::KingHitpoints => Percentages {
                per_level: self.hitpoint_increase_percent_per_king_level,
                at_cap: self.hitpoint_increase_percent_per_king_level_at_tournament_cap,
                after_cap: self.hitpoint_increase_percent_per_king_level_after_tournament_cap,
            },
            ScalingMode::TowerDamage => Percentages {
                per_level: self.damage_increase_percent_per_tower_level,
                at_cap: self.damage_increase_percent_per_tower_level_at_tournament_cap,
                after_cap: self.damage_increase_percent_per_tower_level_after_tournament_cap,
            },
            ScalingMode::TowerHitpoints => Percentages {
                per_level: self.hitpoint_increase_percent_per_tower_level,
                at_cap: self.hitpoint_increase_percent_per_tower_level_at_tournament_cap,
                after_cap: self.hitpoint_increase_percent_per_tower_level_after_tournament_cap,
            },
            ScalingMode::None | ScalingMode::CardDamage | ScalingMode::CardHitpoints => UNSCALED,
        }
    }
}
