//! The match-wide settings the movement pass reads, from the standard game's published values.

use crate::pathfinding::grid::pathfinding_globals;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MovementGlobals {
    pub width: i32,
    pub touchdown_restricted_side_movement: bool,
    pub same_path_epsilon: i32,
    pub friendly_only_occlusions: bool,
    pub spawn_pathfind_reached_radius_from_speed: bool,
    pub pushback_end_drops_route: bool,
    pub reset_charge_during_pushback_when_movement_disabled: bool,
    /// 17.456: a jump aims at its own landing cell whatever happens to the route, and its landing drops the route.
    pub jump_owns_target: bool,
}

impl MovementGlobals {
    pub fn for_standard_arena(width: i32) -> Self {
        MovementGlobals {
            width,
            touchdown_restricted_side_movement:
                pathfinding_globals::LOGIC_TOUCHDOWN_RESTRICTED_SIDE_MOVEMENT,
            same_path_epsilon: pathfinding_globals::PATHFINDING_SAMEPATH_EPSILON,
            friendly_only_occlusions: pathfinding_globals::PATHFINDING_FRIENDLYONLY_OCCLUSIONS,
            spawn_pathfind_reached_radius_from_speed:
                pathfinding_globals::LOGIC_SPAWN_PATHFIND_REACHED_RADIUS_FROM_SPEED,
            pushback_end_drops_route: false,
            reset_charge_during_pushback_when_movement_disabled: false,
            jump_owns_target: false,
        }
    }

    pub fn with_jump_owns_target(&self, owns: bool) -> Self {
        MovementGlobals {
            jump_owns_target: owns,
            ..*self
        }
    }

    pub fn with_pushback_end_drops_route(&self, drops: bool) -> Self {
        MovementGlobals {
            pushback_end_drops_route: drops,
            ..*self
        }
    }

    pub fn with_reset_charge_during_pushback_when_movement_disabled(&self, resets: bool) -> Self {
        MovementGlobals {
            reset_charge_during_pushback_when_movement_disabled: resets,
            ..*self
        }
    }
}
