//! A projectile: its flight state, owner and targets, and the actions it carries.
//! Split: construct.rs, launches.rs, flight.rs, finishes.rs, actions.rs,
//! capture_hosts.rs, amounts.rs, hooks.rs.

mod action_launch;
mod actions;
mod amounts;
mod capture_hosts;
mod construct;
mod finishes;
mod flight;
mod hooks;
mod launches;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::battle::action::action_holder::ActionHolder;
use crate::battle::battle_entity::BattleEntity;
use crate::battle::projectile::projectile_chain::ProjectileChainRef;
use crate::battle::projectile::projectile_data::ProjectileData;
use crate::battle::projectile::projectile_group::ProjectileGroupRef;
use crate::pathfinding::grid_entities::EntityRef;

pub use action_launch::*;
pub use actions::*;
pub use amounts::*;
pub use capture_hosts::*;
pub use finishes::*;
pub use flight::*;
pub use hooks::*;
pub use launches::*;

pub const STEP_MS: i32 = 50;
pub const HOP_DELAY_MS: i32 = 150;
pub const PERCENT: i32 = 100;
pub const DEFLECTED_UNITS: &str = "DEFLECTED_PRJ_UNITS_DMG_MUL";
pub const DEFLECTED_TOWERS: &str = "DEFLECTED_PRJ_TOWERS_DMG_MUL";
pub const DEFLECTED_SPELL_TOWERS: &str = "DEFLECTED_SPELL_TOWERS_DMG_MUL";

#[derive(Clone, Debug)]
pub struct ProjectileEntity {
    pub base: BattleEntity,
    pub data: Arc<ProjectileData>,
    pub side: i32,
    pub deflections: i32,
    pub group: Option<ProjectileGroupRef>,
    pub owner: Option<EntityRef>,
    pub deploy_index: i32,
    pub cast_id: i32,
    pub variables: BTreeMap<i32, i32>,
    pub owner_id: i32,
    pub root: Option<EntityRef>,
    pub area_launcher: Option<EntityRef>,
    pub target: Option<EntityRef>,
    pub area_target: Option<EntityRef>,
    pub homing_target: Option<EntityRef>,
    pub homing_time_ms: i32,
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub start_x: i32,
    pub start_y: i32,
    pub start_z: i32,
    pub aim_x: i32,
    pub aim_y: i32,
    pub aim_z: i32,
    pub packed_level: i32,
    pub facing: i32,
    pub released: bool,
    pub hooked: bool,
    pub target_held_in_flight: bool,
    pub first_visit: bool,
    pub delay_ms: i32,
    pub speed_override: i32,
    pub hit_ids: Vec<i32>,
    /// libg +0x230: ids a travelling hit ran the OnHitTargetAction on; never cleared with `hit_ids`.
    pub on_hit_ids: Vec<i32>,
    pub chained_hits: i32,
    pub spawn_chain: i32,
    /// 17.456 (libg 0x12b787c, +0x1f8): the row an impact spawned this from, which it spawns in turn when its
    /// own row names none.
    pub chain_projectile: Option<Arc<ProjectileData>>,
    pub group_id: i32,
    pub spawned_by_impact: bool,
    /// The projectile whose impact spawned this one, while it is in the battle (a reaction's creator).
    pub impact_parent: Option<EntityRef>,
    pub chain: Option<ProjectileChainRef>,
    pub ring_x: i32,
    pub ring_y: i32,
    pub pingpong_time_ms: i32,
    pub pingpong_distance: i32,
    pub pingpong_step_ms: i32,
    pub action_holder: Option<ActionHolder>,
    pub clone: bool,
    pub pending_registered: bool,
}
