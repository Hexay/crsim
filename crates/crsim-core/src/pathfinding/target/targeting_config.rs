//! The per-character columns the targeting code reads about one entity. `Default` is zero, false
//! and None throughout; build variants with struct-update syntax.
//! The key and the sequence lists are shared (`Arc`), never written after
//! construction, so the targeting copies the visits make do not allocate.

use std::sync::Arc;

use super::attack_sequence_entry::AttackSequenceEntry;
use super::targeting_state::TargetingState;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TargetingConfig {
    pub config_key: Option<Arc<str>>,
    pub range: i32,
    pub minimum_range: i32,
    pub special_range: i32,
    pub collision_radius: i32,
    pub sight_range: i32,
    pub sight_range_for_characters: i32,
    pub sight_clip: i32,
    pub sight_clip_side: i32,
    pub attack_sequence_mode: i32,
    pub attack_sequence_length: i32,
    pub attack_sequence_step_ids: Option<Arc<[i32]>>,
    pub attack_sequence_step_before_start: i32,
    /// Every builder maps each entry to a record, so no inner Option.
    pub attack_sequence_entries: Option<Arc<[AttackSequenceEntry]>>,
    pub target_lowest_hp: bool,
    pub is_building: bool,
    pub is_summoner_tower: bool,
    pub building_target: bool,
    pub target_only_buildings: bool,
    pub target_only_troops: bool,
    pub target_only_towers: bool,
    pub target_only_king_tower: bool,
    pub do_not_target_towers: bool,
    pub attacks_ground: bool,
    pub attacks_air: bool,
    pub suck_elixir_speed: i32,
    pub dash_count: i32,
    pub ignore_targets_with_buff: bool,
    pub deprioritize_targets_with_buff: bool,
    pub morph_keep_target: bool,
    pub life_time: i32,
    pub has_projectile: bool,
    pub has_special_projectile: bool,
    pub hit_speed: i32,
    pub load_time: i32,
    pub load_first_hit: bool,
    pub load_after_retarget: bool,
    pub reset_hit_timer_when_no_target: bool,
    pub reselects_every_visit: bool,
    pub drops_reference_after_attack: bool,
    pub dash_cooldown: i32,
    pub dash_min_range: i32,
    pub dash_max_range: i32,
    pub dash_distance: i32,
    pub dash_landing_time: i32,
    pub dashing_pushback: i32,
    pub dash_stops_at_contact: bool,
    pub has_dash_start_effect: bool,
    pub special_min_range: i32,
    pub special_load_time: i32,
    pub special_charge_time: i32,
    pub special_ignore_buildings: bool,
    pub special_attacks_to_ignore_list: bool,
    pub burst: i32,
    pub burst_delay: i32,
    pub burst_keep_target: bool,
    pub multiple_targets: i32,
    pub unique_multiple_targets: bool,
    pub all_targets_hit: bool,
    pub remember_multiple_targets: bool,
    pub attack_dash_time: i32,
    pub attack_finish_time: i32,
    pub override_attack_finish_time: bool,
    pub keep_target_with_pending_damage: bool,
    pub jump_height: i32,
    pub has_on_starting_attack_action: bool,
    pub has_hit_effect: bool,
    pub hit_effect_variant: i32,
    pub burst_affect_animation: bool,
    pub stop_time_after_attack: i32,
    pub crown_tower_damage_percent: i32,
    pub area_damage_radius: i32,
    pub self_as_aoe_center: bool,
    pub keep_charging_after_attack: bool,
    pub dash_immune_to_damage_time: i32,
}

impl TargetingConfig {
    pub const STANDARD_SIGHT_CLIP: i32 = 1000;

    pub fn for_unit(
        raw_range: i32,
        sight_range: i32,
        collision_radius: i32,
        hit_speed_ms: i32,
        load_time_ms: i32,
        attacks_ground: bool,
        attacks_air: bool,
    ) -> Self {
        TargetingConfig {
            config_key: Some("unit".into()),
            range: raw_range,
            sight_range,
            collision_radius,
            hit_speed: hit_speed_ms,
            load_time: load_time_ms,
            attacks_ground,
            attacks_air,
            sight_clip: Self::STANDARD_SIGHT_CLIP,
            attack_sequence_length: 1,
            attack_sequence_step_ids: Some(Arc::new([0])),
            attack_sequence_entries: Some(Arc::new([AttackSequenceEntry::none()])),
            ..TargetingConfig::default()
        }
    }

    pub fn tower(
        config_key: &str,
        raw_range: i32,
        sight_range: i32,
        collision_radius: i32,
        hit_speed_ms: i32,
        load_time_ms: i32,
        summoner_tower: bool,
    ) -> Self {
        TargetingConfig {
            config_key: Some(config_key.into()),
            range: raw_range,
            sight_range,
            collision_radius,
            hit_speed: hit_speed_ms,
            load_time: load_time_ms,
            attacks_ground: true,
            attacks_air: true,
            is_building: true,
            is_summoner_tower: summoner_tower,
            sight_clip: Self::STANDARD_SIGHT_CLIP,
            attack_sequence_length: 1,
            attack_sequence_step_ids: Some(Arc::new([0])),
            attack_sequence_entries: Some(Arc::new([AttackSequenceEntry::none()])),
            ..TargetingConfig::default()
        }
    }

    pub fn entry(&self, step_id: i32) -> Option<AttackSequenceEntry> {
        let entries = self.attack_sequence_entries.as_ref()?;
        if step_id < 0 || step_id as usize >= entries.len() {
            return None;
        }
        Some(entries[step_id as usize])
    }

    pub fn multiple_targets_at(&self, index: i32) -> i32 {
        if index != TargetingState::NO_SEQUENCE_STEP
            && let Some(step) = self.entry(self.step_id(index))
            && step.multiple_targets_override != AttackSequenceEntry::NO_OVERRIDE
        {
            return step.multiple_targets_override;
        }
        self.multiple_targets
    }

    pub fn remembers_targets_at(&self, index: i32) -> bool {
        if index >= 0
            && index < self.attack_sequence_length
            && let Some(step) = self.entry(self.step_id(index))
            && step.remember_multiple_targets != AttackSequenceEntry::NO_OVERRIDE
        {
            return step.remember_multiple_targets != 0;
        }
        self.remember_multiple_targets
    }

    pub fn remembers_any_targets(&self) -> bool {
        if self.remember_multiple_targets {
            return true;
        }
        if let Some(entries) = &self.attack_sequence_entries {
            for step in entries.iter() {
                if step.remember_multiple_targets == 1 {
                    return true;
                }
            }
        }
        false
    }

    pub fn attack_start_delay_at(&self, index: i32) -> i32 {
        if index < 0 || index >= self.attack_sequence_length {
            return 0;
        }
        match self.entry(self.step_id(index)) {
            None => 0,
            Some(step) => step.attack_start_delay,
        }
    }

    pub fn step_id(&self, index: i32) -> i32 {
        match &self.attack_sequence_step_ids {
            Some(ids) if index >= 0 && (index as usize) < ids.len() => ids[index as usize],
            _ => self.attack_sequence_step_before_start,
        }
    }
}
