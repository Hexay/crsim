//! The working state of one entity's targeting component: its reference and its attack timing.
//! Every field starts at zero, false or empty; `new` takes the owner and its columns.

use super::targeting_config::TargetingConfig;
use super::targeting_globals::TargetingGlobals;
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TargetingState {
    pub owner: EntityRef,
    pub config: TargetingConfig,
    pub globals: TargetingGlobals,
    pub targeting_component_active: bool,
    pub movement_component_active: bool,
    pub route_leads_away: bool,
    pub target_locking_buffs: i32,

    pub reference: Option<EntityRef>,
    /// Whether a reference listener is set; the listener is `TargetViews::reference_stored`.
    pub has_reference_listener: bool,
    pub previous_reference: Option<EntityRef>,
    pub kept_by_pending_damage_check: bool,
    pub hit_started: bool,
    pub last_reference_x: i32,
    pub last_reference_y: i32,
    pub last_reference_z: i32,

    pub retarget_cooldown_ms: i32,
    pub attack_sequence_index: i32,
    pub attack_timer_ms: i32,
    pub load_timer_ms: i32,
    pub charge_strike: bool,
    pub instant_hit: bool,
    pub attack_time_rounded_up: bool,
    pub attack_resume_flag: bool,
    pub hit_in_progress: bool,
    pub hit_in_progress_without_reference: bool,
    pub attack_block_timer_ms: i32,
    pub visit_suspended: bool,
    pub resume_delay_elapsed_ms: i32,
    pub resume_delay_ms: i32,
    pub visit_hold_ms: i32,
    pub target_lost_timer_ms: i32,

    pub special_load_pending: bool,
    pub special_load_timer_ms: i32,
    pub special_charge_timer_ms: i32,
    pub dash_windup_ms: i32,

    pub burst_progress_ms: i32,
    pub burst_origin_x: i32,
    pub burst_origin_y: i32,
    pub burst_delay_timer_ms: i32,

    pub hit_target_ids: Vec<i32>,
    pub remembered_target_ids: Vec<i32>,
    pub attack_start_delay_ms: i32,
    pub dash_chain_count: i32,
    pub dash_first_x: i32,
    pub dash_first_y: i32,
    pub alive_check_bypass: bool,
    pub skip_selection_next_visit: bool,
    pub hit_bookkeeping_count: i32,
    pub hit_bookkeeping_flag: i32,
}

impl TargetingState {
    pub const NO_SEQUENCE_STEP: i32 = -1;

    pub fn new(owner: EntityRef, config: TargetingConfig) -> Self {
        TargetingState {
            owner,
            config,
            globals: TargetingGlobals::standard_1v1(),
            targeting_component_active: true,
            movement_component_active: false,
            route_leads_away: false,
            target_locking_buffs: 0,
            reference: None,
            has_reference_listener: false,
            previous_reference: None,
            kept_by_pending_damage_check: false,
            hit_started: false,
            last_reference_x: 0,
            last_reference_y: 0,
            last_reference_z: 0,
            retarget_cooldown_ms: 0,
            attack_sequence_index: 0,
            attack_timer_ms: 0,
            load_timer_ms: 0,
            charge_strike: false,
            instant_hit: false,
            attack_time_rounded_up: false,
            attack_resume_flag: false,
            hit_in_progress: false,
            hit_in_progress_without_reference: false,
            attack_block_timer_ms: 0,
            visit_suspended: false,
            resume_delay_elapsed_ms: 0,
            resume_delay_ms: 0,
            visit_hold_ms: 0,
            target_lost_timer_ms: 0,
            special_load_pending: false,
            special_load_timer_ms: 0,
            special_charge_timer_ms: 0,
            dash_windup_ms: 0,
            burst_progress_ms: 0,
            burst_origin_x: 0,
            burst_origin_y: 0,
            burst_delay_timer_ms: 0,
            hit_target_ids: Vec::new(),
            remembered_target_ids: Vec::new(),
            attack_start_delay_ms: 0,
            dash_chain_count: 0,
            dash_first_x: 0,
            dash_first_y: 0,
            alive_check_bypass: false,
            skip_selection_next_visit: false,
            hit_bookkeeping_count: 0,
            hit_bookkeeping_flag: 0,
        }
    }

    pub fn clear_attack(&mut self) {
        self.attack_timer_ms = 0;
        self.hit_in_progress = false;
        self.hit_in_progress_without_reference = false;
        self.burst_progress_ms = 0;
        self.attack_resume_flag = false;
        self.target_lost_timer_ms = 0;
        self.resume_delay_elapsed_ms = 0;
        self.resume_delay_ms = 0;
    }

    pub fn store_reference_position(&mut self, w: &impl GridEntities) {
        if let Some(reference) = self.reference {
            self.last_reference_x = w.grid(reference).x;
            self.last_reference_y = w.grid(reference).y;
        }
    }

    /// Takes every field `written` changed from `before` (a copy that battle code wrote while
    /// `self` was held out of its slot). The destructuring is exhaustive
    /// so a new field cannot be missed.
    pub fn merge_writes(&mut self, before: &TargetingState, written: &TargetingState) {
        let TargetingState {
            owner, config, globals, targeting_component_active, movement_component_active,
            route_leads_away, target_locking_buffs, reference, has_reference_listener,
            previous_reference, kept_by_pending_damage_check, hit_started, last_reference_x,
            last_reference_y, last_reference_z, retarget_cooldown_ms, attack_sequence_index,
            attack_timer_ms, load_timer_ms, charge_strike, instant_hit, attack_time_rounded_up,
            attack_resume_flag, hit_in_progress, hit_in_progress_without_reference,
            attack_block_timer_ms, visit_suspended, resume_delay_elapsed_ms, resume_delay_ms,
            visit_hold_ms, target_lost_timer_ms, special_load_pending, special_load_timer_ms,
            special_charge_timer_ms, dash_windup_ms, burst_progress_ms, burst_origin_x,
            burst_origin_y, burst_delay_timer_ms, hit_target_ids, remembered_target_ids,
            attack_start_delay_ms, dash_chain_count, dash_first_x, dash_first_y, alive_check_bypass,
            skip_selection_next_visit, hit_bookkeeping_count, hit_bookkeeping_flag,
        } = written;
        macro_rules! take {
            ($($f:ident),* $(,)?) => {
                $(if *$f != before.$f {
                    self.$f = $f.clone();
                })*
            };
        }
        take!(
            owner, config, globals, targeting_component_active, movement_component_active,
            route_leads_away, target_locking_buffs, reference, has_reference_listener,
            previous_reference, kept_by_pending_damage_check, hit_started, last_reference_x,
            last_reference_y, last_reference_z, retarget_cooldown_ms, attack_sequence_index,
            attack_timer_ms, load_timer_ms, charge_strike, instant_hit, attack_time_rounded_up,
            attack_resume_flag, hit_in_progress, hit_in_progress_without_reference,
            attack_block_timer_ms, visit_suspended, resume_delay_elapsed_ms, resume_delay_ms,
            visit_hold_ms, target_lost_timer_ms, special_load_pending, special_load_timer_ms,
            special_charge_timer_ms, dash_windup_ms, burst_progress_ms, burst_origin_x,
            burst_origin_y, burst_delay_timer_ms, hit_target_ids, remembered_target_ids,
            attack_start_delay_ms, dash_chain_count, dash_first_x, dash_first_y, alive_check_bypass,
            skip_selection_next_visit, hit_bookkeeping_count, hit_bookkeeping_flag,
        );
    }
}
