//! Which of an entity's buffs its row's three slots list: stops, slows, timed, forever; each oldest first.

use crsim_core::battle::unit::buff_instance::{BuffInstance, FOREVER as BUFF_FOREVER};

pub const STOPS: i32 = 0;
pub const SLOWS: i32 = 1;
pub const TIMED: i32 = 2;
pub const FOREVER: i32 = 3;

pub fn rank(speed_multiplier: i32, hit_speed_multiplier: i32, remaining_ms: i32) -> i32 {
    if speed_multiplier <= -100 || hit_speed_multiplier <= -100 {
        return STOPS;
    }
    if speed_multiplier < 0 || hit_speed_multiplier < 0 {
        return SLOWS;
    }
    if remaining_ms == BUFF_FOREVER { FOREVER } else { TIMED }
}

fn rank_of(item: &BuffInstance) -> i32 {
    rank(item.buff.speed_multiplier, item.buff.hit_speed_multiplier, item.remaining)
}

/// Fills `slots` with indices into `items`; returns how many were filled.
pub fn fill(items: &[BuffInstance], slots: &mut [usize]) -> usize {
    let mut filled = 0;
    for r in STOPS..=FOREVER {
        for (i, item) in items.iter().enumerate() {
            if filled == slots.len() {
                return filled;
            }
            if rank_of(item) == r {
                slots[filled] = i;
                filled += 1;
            }
        }
    }
    filled
}
