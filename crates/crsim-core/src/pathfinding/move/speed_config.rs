//! The card speed columns the speed budget and the push gate read, in game units per tick.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpeedConfig {
    pub speed: i32,
    pub jump_speed: i32,
    pub spawn_pathfind_speed: i32,
    pub ingame_pathfind_speed: i32,
    pub charge_speed_multiplier: i32,
    pub ingame_pathfind_visible: bool,
}

impl SpeedConfig {
    pub const NEUTRAL_CHARGE_MULTIPLIER: i32 = 100;

    pub fn for_ground_unit(raw_speed: i32) -> Self {
        SpeedConfig {
            speed: raw_speed,
            jump_speed: 0,
            spawn_pathfind_speed: 0,
            ingame_pathfind_speed: 0,
            charge_speed_multiplier: SpeedConfig::NEUTRAL_CHARGE_MULTIPLIER,
            ingame_pathfind_visible: false,
        }
    }

    pub fn with_charge_multiplier(&self, multiplier: i32) -> Self {
        SpeedConfig {
            charge_speed_multiplier: multiplier,
            ..*self
        }
    }

    pub fn with_jump_speed(&self, speed: i32) -> Self {
        SpeedConfig {
            jump_speed: speed,
            ..*self
        }
    }

    pub fn with_spawn_pathfind_speed(&self, speed: i32) -> Self {
        SpeedConfig {
            spawn_pathfind_speed: speed,
            ..*self
        }
    }

    pub fn with_ingame_pathfind(&self, speed: i32, visible: bool) -> Self {
        SpeedConfig {
            ingame_pathfind_speed: speed,
            ingame_pathfind_visible: visible,
            ..*self
        }
    }
}
