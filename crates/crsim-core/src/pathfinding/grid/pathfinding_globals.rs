//! Balance and pathfinding constants of the standard game, named by their published keys.

pub const PATHFINDING_DEFAULT_COST: i32 = 8;
pub const PATHFINDING_ROAD_COST: i32 = 5;
pub const PATHFINDING_MATCHINGROAD_COST: i32 = 5;
pub const PATHFINDING_WATER_COST: i32 = 7;
pub const PATHFINDING_BLOCKED_COST: i32 = 50;
pub const PATHFINDING_BUILDING_COST: i32 = 50;

pub const PATHFINDING_HEURISTIC_METHOD: i32 = 1;
pub const PATHFINDING_DEFAULTHEURISTIC_COST: i32 = 5;
pub const PATHFINDING_REFRESH_OPENNODES: bool = true;
pub const PATHFINDING_REOPEN_CLOSEDNODES: bool = false;
pub const PATHFINDING_SAMEPATH_EPSILON: i32 = 3;
pub const NEW_PATHFINDING_CODE: bool = true;
pub const DISABLE_PATH_LINEID: bool = true;

pub const PATHFINDING_DYNAMIC_OCCLUSIONS: bool = true;
pub const PATHFINDING_FRIENDLYONLY_OCCLUSIONS: bool = true;

pub const KS_POS_TO_TARGET_FLYING_NO_WATER: bool = true;
pub const KS_POS_TO_TARGET_GROUND_AVOID_BUILDINGS: bool = true;

pub const ADD_CHARACTER_RANGE_TO_RADIUS: bool = true;
pub const EXTRA_SIGHT_RANGE_TO_BUILDING: i32 = 0;
pub const EXTRA_SIGHT_RANGE_TO_CROWN_TOWERS: i32 = 2000;
pub const LOGIC_RANGE_EXTENSION_TO_KEEP_TARGET: i32 = 25;
pub const LOGIC_CHARACTER_CONTINUOUS_DAMAGE_ATTACK_CLOSER: i32 = 500;
/// The finishing-attack latch survives five ticks and clears on the sixth.
pub const ATTACK_FINISH_TIME_MS: i32 = 250;

pub const LOGIC_SPAWN_PATHFIND_REACHED_RADIUS_FROM_SPEED: bool = true;
pub const LOGIC_TOUCHDOWN_RESTRICTED_SIDE_MOVEMENT: bool = true;
pub const LOGIC_TOUCHDOWN_BUILDING_ON_EDGE_SEPARATE: bool = true;
pub const LOGIC_PATHFIND_BACKWARDS_TRY_KEEP_TARGET: bool = true;
pub const LOGIC_XPOS_BASED_TOWER_TARGETING: bool = true;
pub const LOGIC_DEFAULT_TARGET_USE_LANE_ID: bool = false;
/// Published key "LOGIC_PRINCESS_TOWERS_ALWAYS_AS DEFAULT_TARGET" (literal space).
pub const LOGIC_PRINCESS_TOWERS_ALWAYS_AS_DEFAULT_TARGET: bool = true;
