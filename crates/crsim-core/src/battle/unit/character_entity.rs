//! A troop or building on the arena: its grid unit state, state setter, group and chain, spawner,
//! riders, clone, ability and morph state: constants and fields.
//! The character_entity/*.rs children hold the methods.

mod ability;
mod attack_hosts;
mod capture_hosts;
mod clone;
mod components;
mod construct;
mod dash;
mod ghost_hosts;
mod group;
mod hiding;
mod morph;
mod movement_chain;
mod net_hosts;
mod targeting_host;
mod grid_hosts;
mod push;
mod runs;
mod snipe_hosts;
mod swap;
mod warp_hosts;

pub use ability::*;
pub use attack_hosts::*;
pub use capture_hosts::*;
pub use clone::*;
pub use components::*;
pub use construct::*;
pub use dash::*;
pub use ghost_hosts::*;
pub use group::*;
pub use hiding::*;
pub use morph::*;
pub use movement_chain::*;
pub use net_hosts::*;
pub use targeting_host::*;
pub use grid_hosts::*;
pub use push::*;
pub use runs::*;
pub use snipe_hosts::*;
pub use swap::*;
pub use warp_hosts::*;

use crate::battle::action::action_ref::ActionRef;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_state_setter::GridStateSetter;
use crate::pathfinding::grid_unit_state::GridUnitState;
use crate::pathfinding::state::resume_helper::StateCalls;
use crate::pathfinding::state::state_queries::StateQueries;

use super::world_entity::WorldEntity;

pub const TARGETING_SLOT: i32 = 0;
pub const MOVEMENT_SLOT: i32 = 1;
pub const HIT_POINTS_SLOT: i32 = 2;
#[allow(dead_code)] // TODO: read by dash/turn movement
const FACING_LENGTH: i32 = 256;
const DASH_HIT_EXTENSION: i32 = 500;
const LANDING_HOLD_START_MS: i32 = 50;
const FOLLOWER_STEP: i32 = 100;
#[allow(dead_code)] // TODO: read by dash/turn movement
const DEPLOY_STEP_MS: i32 = 50;
const START_BUFF_TIME_MS: i32 = 100_000;
const NOT_ATTACKING_BUFF_TIME_MS: i32 = 180_000;
const HIT_NOT_ATTACKING_MS: i32 = 50;
const DEATH_PUSHBACK_STEP: i32 = 250;
const CLONE_PRESERVE_SHIELD: bool = true;
const CLONE_MOVE_PARENT: bool = true;
#[allow(dead_code)] // TODO: read by dash/turn movement
const GOLDEN_KNIGHT_ONLY_DASH_FORWARD: bool = true;
#[allow(dead_code)] // TODO: read by dash/turn movement
const LOGIC_CHAIN_DASH_STOP_AT_TOWER: bool = true;
#[allow(dead_code)] // TODO: read by dash/turn movement
const SNIPE_HIT_STEP: i32 = 100;
#[allow(dead_code)] // TODO: read by dash/turn movement
const COUNTER_SCALE_STEP_MS: i32 = 50;

/// The pushback-query, movement-request and dasher hosts are structs in grid_hosts.rs; the
/// three components are the entity's slots (components.rs).
#[derive(Clone, Debug)]
pub struct CharacterEntity {
    pub entity: WorldEntity,
    /// Gotcha: `unit.targeting`/`unit.selection` are stale between visits; the live copies are
    /// `entity.targeting`/`entity.selection`. Swap them in for a grid visit (`swap_unit_components`).
    pub unit: Option<GridUnitState>,
    pub setter: GridStateSetter,
    pub state_calls: StateCalls,
    pub speed_budget: i32,
    pub start_on_admission: bool,
    pub group: Vec<EntityRef>,
    pub group_source: Option<EntityRef>,
    pub chained: bool,
    pub chain_previous: Option<EntityRef>,
    pub chain_next: Option<EntityRef>,
    pub spawn_timer: i32,
    pub collector_timer_ms: i32,
    pub spawn_wave_made: i32,
    pub spawn_row_turn: i32,
    pub spawns_left: i32,
    pub destroyed_at_limit: bool,
    pub parent: Option<EntityRef>,
    pub attach_angle: i32,
    pub riders: Vec<EntityRef>,
    pub released: bool,
    pub charged: bool,
    pub not_attacking_timer_ms: i32,
    pub kamikaze_hit_ended: bool,
    pub clone: bool,
    pub souls: i32,
    pub undelivered_cost: i32,
    /// Reached by a RefundUntilGroupDelivered cast and not yet delivered (`AbilityData`).
    pub group_delivery_pending: bool,
    pub deploy_index: i32,
    pub starting_attack_row: Option<ActionRef>,
    /// `[target_id, priority]` pairs.
    pub target_queue: Vec<[i32; 2]>,
    pub charge_action_row: Option<ActionRef>,
    pub morphed: bool,
    /// The object a 17.456 ActionMorph made of it, which its removal hands its targeting references to.
    pub morphed_into: Option<EntityRef>,
    pub state_queries: Option<StateQueries>,
    pub state_queries_movement: bool,
    pub state_queries_deploy_step_ms: i32,
}

impl CharacterEntity {
    /// Moves the live targeting and selection into `unit` for a grid visit, or back after it.
    pub fn swap_unit_components(&mut self) {
        if let Some(unit) = &mut self.unit {
            std::mem::swap(&mut unit.targeting, &mut self.entity.targeting);
            std::mem::swap(&mut unit.selection, &mut self.entity.selection);
        }
    }
}
