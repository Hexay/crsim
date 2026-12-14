//! The published scaling row of one rarity: its relative level (levels below its first), its level
//! count, and the multiplier in hundredths per step above the first level (entry 0 is level two).

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "$class", rename = "RarityTable", rename_all = "camelCase")]
pub struct RarityTable {
    pub name: &'static str,
    pub relative_level: i32,
    pub level_count: i32,
    pub power_level_multiplier: &'static [i32],
}

impl RarityTable {
    pub const COMMON: RarityTable = RarityTable {
        name: "Common",
        relative_level: 0,
        level_count: 16,
        power_level_multiplier: &[
            110, 121, 133, 146, 160, 176, 193, 212, 233, 256, 281, 309, 339, 372, 409, 450, 495,
            545, 600,
        ],
    };

    pub const RARE: RarityTable = RarityTable {
        name: "Rare",
        relative_level: 2,
        level_count: 14,
        power_level_multiplier: &[
            110, 121, 133, 146, 160, 176, 193, 212, 233, 256, 281, 309, 339, 372, 409, 450, 495,
        ],
    };

    pub const EPIC: RarityTable = RarityTable {
        name: "Epic",
        relative_level: 5,
        level_count: 11,
        power_level_multiplier: &[
            110, 121, 133, 146, 160, 176, 193, 212, 233, 256, 281, 309, 339, 372,
        ],
    };

    pub const LEGENDARY: RarityTable = RarityTable {
        name: "Legendary",
        relative_level: 8,
        level_count: 8,
        power_level_multiplier: &[110, 121, 133, 146, 160, 176, 193, 212, 233, 256, 281],
    };

    pub const CHAMPION: RarityTable = RarityTable {
        name: "Champion",
        relative_level: 10,
        level_count: 6,
        power_level_multiplier: &[110, 121, 133, 146, 160, 176, 193, 212, 233],
    };

    pub const EXPERIMENTAL: RarityTable = RarityTable {
        name: "Experimental",
        relative_level: 8,
        level_count: 8,
        power_level_multiplier: &[110, 121, 133, 146, 160, 176, 193, 212, 233],
    };

    pub const PUBLISHED: [RarityTable; 6] = [
        Self::COMMON,
        Self::RARE,
        Self::EPIC,
        Self::LEGENDARY,
        Self::CHAMPION,
        Self::EXPERIMENTAL,
    ];

    pub fn first_level(&self) -> i32 {
        self.relative_level + 1
    }

    /// Past the table, 100 compounded by a tenth `index + 1` times, truncated at every step.
    pub fn multiplier(&self, index: i32) -> i32 {
        if index < 0 {
            panic!("multiplier index must not be negative, got {index}");
        }
        if self.power_level_multiplier.len() > index as usize {
            return self.power_level_multiplier[index as usize];
        }
        let mut multiplier = 100;
        for _ in 0..=index {
            multiplier += multiplier / 10;
        }
        multiplier
    }
}
