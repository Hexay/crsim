//! The match-wide settings the entity state visit reads.

use crate::pathfinding::grid::pathfinding_globals;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StateVisitGlobals {
    pub attack_finish_time_ms: i32,
}

impl StateVisitGlobals {
    pub const STANDARD: StateVisitGlobals = StateVisitGlobals {
        attack_finish_time_ms: pathfinding_globals::ATTACK_FINISH_TIME_MS,
    };

    pub fn standard() -> StateVisitGlobals {
        Self::STANDARD
    }
}
