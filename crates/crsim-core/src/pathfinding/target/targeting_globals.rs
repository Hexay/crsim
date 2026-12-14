//! The balance switches the targeting visit and the validator read beyond `PathfindingGlobals`.
//! `Default` is all zero/false; the published values are `standard_1v1`.

use crate::pathfinding::grid::pathfinding_globals;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TargetingGlobals {
    pub range_extension_to_keep_target: i32,
    pub attack_finish_time_ms: i32,
    pub preserve_target_if_hit_started: bool,
    pub current_target_ignores_pending_damage: bool,
    pub compare_using_hit_started: bool,
    pub clear_special_load_on_reference_loss: bool,
    pub load_first_hit_reset_timer_when_zapped: bool,
    pub load_first_hit_reset_timer_after_attack: bool,
    pub load_first_hit_keep_loaded_after_discard: bool,
    pub pending_damage_ignore_if_duration_less: i32,
    pub cancel_hit_from_long_distance: bool,
    pub cancel_hit_from_long_distance_range: i32,
}

impl TargetingGlobals {
    /// `TargetingGlobals.standard1v1()`.
    pub const fn standard_1v1() -> Self {
        TargetingGlobals {
            range_extension_to_keep_target:
                pathfinding_globals::LOGIC_RANGE_EXTENSION_TO_KEEP_TARGET,
            attack_finish_time_ms: 250,
            preserve_target_if_hit_started: true,
            current_target_ignores_pending_damage: true,
            compare_using_hit_started: true,
            clear_special_load_on_reference_loss: true,
            load_first_hit_reset_timer_when_zapped: true,
            load_first_hit_reset_timer_after_attack: true,
            load_first_hit_keep_loaded_after_discard: true,
            pending_damage_ignore_if_duration_less: 600,
            cancel_hit_from_long_distance: true,
            cancel_hit_from_long_distance_range: 1500,
        }
    }
}
