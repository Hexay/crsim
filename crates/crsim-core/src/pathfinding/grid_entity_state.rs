//! The seventeen `GridEntity` states and the state masks that gate movement (bit n = state n).

pub const STANDING: i32 = 0;
pub const MOVING: i32 = 1;
pub const ATTACKING: i32 = 2;
pub const DASHING: i32 = 3;
pub const DEPLOYING: i32 = 4;
pub const JUMPING: i32 = 5;
pub const SPAWN_PATHFIND: i32 = 6;
pub const INGAME_PATHFIND: i32 = 7;
pub const CLONE_SETUP: i32 = 8;
pub const MORPHING: i32 = 9;
pub const CASTING: i32 = 10;
pub const WAITING_TO_DEPLOY: i32 = 11;
pub const FOLLOWING_REMOVED: i32 = 12;
pub const FOLLOWING_REMOVED_BUILDING: i32 = 13;
pub const COMPONENTS_DISABLED: i32 = 14;
pub const ROUTE_FOLLOWING_ALTERNATE: i32 = 15;
pub const ABILITY_FOLLOW_UP: i32 = 16;
pub const MAX_STATE: i32 = ABILITY_FOLLOW_UP;

pub const SPEED_ZERO_STATES: i32 = 0x3415;
pub const FACING_GATE_MASK: i32 = 0x3515;
pub const AVOIDANCE_GATE_MASK: i32 = 0x35ed;
pub const PUSH_GATE_MASK: i32 = 0x3140;
pub const DELAY_SKIP_MASK: i32 = 0x850;

/// States above 13 are never selected, matching the masks' width.
pub fn in_mask(state: i32, mask: i32) -> bool {
    (0..=13).contains(&state) && ((mask >> state) & 1) != 0
}
