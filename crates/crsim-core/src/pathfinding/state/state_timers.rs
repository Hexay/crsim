//! The per-entity countdowns and flags the entity state visit owns that do not live on
//! `GridEntity`; milliseconds, 50 a tick.

use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StateTimers {
    /// A spawned unit's first-tick untargetability, cleared once `spawn_immune_elapsed_ms` passes
    /// the attack-finish time.
    pub spawn_immune: bool,
    pub spawn_immune_elapsed_ms: i32,
    pub dash_immunity_remaining_ms: i32,
    /// `dash_immunity_remaining_ms` when this tick's visit began.
    pub dash_immunity_at_visit_ms: i32,
    pub morph_countdown_ms: i32,
    pub ability_warning_countdown: i32,
    pub ability_countdown: i32,
    pub ability_ready: bool,
    pub removal_requested: bool,
    pub stops_at_goal_row: bool,
    pub attached: bool,
    /// The followed object, read through `FollowedObjects`, or None.
    pub follow_target: Option<EntityRef>,
    /// See `hide_handler`.
    pub hide_counter_ms: i32,
}
