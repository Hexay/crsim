//! A level as an entity carries it: the rarity's relative level above bit 8 and the signed steps
//! above the rarity's first level in the low byte.

use super::rarity_table::RarityTable;

/// Re-bases a packed level (or a bare level index counted from 0) on a rarity, floored at 0 steps.
pub fn pack(level: i32, rarity: &RarityTable) -> i32 {
    let high = level >> 8;
    let relative = rarity.relative_level;
    if high == relative {
        return level;
    }
    let steps = (high + i32::from(level as i8) - relative).max(0);
    (relative << 8) | (steps & 0xff)
}

pub fn from_level(level: i32, rarity: &RarityTable) -> i32 {
    if level < 1 {
        panic!("a level is counted from 1, got {level}");
    }
    pack(level - 1, rarity)
}

/// No floor: a king level of 0 stands one step below the rarity's first level (steps -1).
pub fn king(level: i32, rarity: &RarityTable) -> i32 {
    if level < 0 {
        panic!("a king's level is counted from 1 or is 0, got {level}");
    }
    pack((rarity.relative_level << 8) | ((level - 1) & 0xff), rarity)
}

pub fn steps(packed: i32) -> i32 {
    i32::from(packed as i8)
}

pub fn relative_level(packed: i32) -> i32 {
    packed >> 8
}

pub fn level(packed: i32) -> i32 {
    relative_level(packed) + steps(packed) + 1
}
