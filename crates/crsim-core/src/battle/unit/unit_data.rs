//! The published columns of one unit or building that the battle reads, unconverted.

use std::sync::Arc;

use serde::Serialize;

use super::ability_data::AbilityData;
use super::attack_sequence::AttackSequence;
use crate::pathfinding::combat::rarity_table::RarityTable;
use crate::battle::projectile::projectile_data::ProjectileData;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "UnitData", rename_all = "camelCase")]
pub struct UnitData {
    pub name: String,
    pub speed: i32,
    pub range: i32,
    pub sight_range: i32,
    pub collision_radius: i32,
    pub mass: i32,
    pub hit_speed_ms: i32,
    pub load_time_ms: i32,
    pub deploy_time_ms: i32,
    pub attacks_ground: bool,
    pub attacks_air: bool,
    pub air: bool,
    pub building: bool,
    pub character_building: bool,
    pub king: bool,
    pub summoner_tower: bool,
    pub hitpoints: i32,
    pub damage: i32,
    pub crown_tower_damage_percent: i32,
    pub rarity: RarityTable,
    pub projectile: Option<Arc<ProjectileData>>,
    pub custom_first_projectile: Option<Arc<ProjectileData>>,
    pub projectile_start_radius: i32,
    pub projectile_start_z: i32,
    pub projectile_y_offset: i32,
    pub multiple_projectiles: i32,
    pub area_damage_radius: i32,
    pub self_as_aoe_center: bool,
    pub override_attack_finish_time: bool,
    pub attack_finish_time_ms: i32,
    pub reset_hit_timer_when_no_target: bool,
    pub spawn_radius: i32,
    pub spawn_angle_shift: i32,
    pub flying_height: i32,
    pub fly_direct_paths: bool,
    /// 17.456 (libg char data +0x3b6): a rider projectiles may still target and hit apart.
    #[serde(skip)]
    pub attached_can_take_damage: bool,
    pub spawn_pathfind_speed: i32,
    pub spawn_pathfind_morph: Option<String>,
    pub ingame_pathfind_speed: i32,
    pub ingame_pathfind_visible: bool,
    pub ingame_pathfind_stop_deploys: bool,
    pub group_projectiles: bool,
    pub spawn_pushback: i32,
    pub spawn_pushback_radius: i32,
    pub tile_size_override: i32,
    pub no_deploy_size_w: i32,
    pub no_deploy_size_h: i32,
    pub attack_push_back: i32,
    pub ignore_pushback: bool,
    pub on_starting_action: Option<String>,
    pub on_death_action: Option<String>,
    pub on_killed_action: Option<String>,
    pub on_killed_done_action: Option<String>,
    pub death_damage: i32,
    pub death_damage_radius: i32,
    pub death_push_back: i32,
    pub death_spawn_character: Option<String>,
    pub death_spawn_count: i32,
    pub death_spawn_character2: Option<String>,
    pub death_spawn_count2: i32,
    pub death_spawn_radius: i32,
    pub death_spawn_deploy_time_ms: i32,
    pub death_area_effect: Option<String>,
    pub death_spawn_pushback: bool,
    pub spawn_const_priority: bool,
    pub death_spawn_min_radius: i32,
    pub death_spawn_projectile: Option<Arc<ProjectileData>>,
    pub unmodelled_death_columns: Vec<String>,
    pub champion: bool,
    pub ability: Option<AbilityData>,
    pub global_id: i32,
    pub life_time_ms: i32,
    pub target_only_buildings: bool,
    pub attack_sequence: AttackSequence,
    pub on_starting_attack_action: Option<String>,
    pub on_attack_action: Option<String>,
    pub on_start_charging_action: Option<String>,
    pub shield_lost_action: Option<String>,
    pub on_damage_taken_action: Option<String>,
    pub on_attack_self_action: Option<String>,
    pub on_hit_target_action: Option<String>,
    /// 17.456 only; see world_entity/own_hooks.rs.
    #[serde(skip)]
    pub on_after_dash_action: Option<String>,
    #[serde(skip)]
    pub on_starting_dash_action: Option<String>,
    #[serde(skip)]
    pub on_target_change_action: Option<String>,
    /// 17.456 only: libg Character_stateVisit (0x12a5bc8) schedules it on a spawn pathfind's arrival.
    #[serde(skip)]
    pub on_deploy_pathfinding_stop_action: Option<String>,
    /// 17.456 only: libg HitpointComp_applyHit (0x12fd494) runs OnDamageTakenAction caused by the hit's attacker
    /// unless OnDamageTakenActionInstigatorAsSelf.
    #[serde(skip)]
    pub damage_taken_cause_is_attacker: bool,
    /// 17.456 only: libg 0x12fbc58 runs it on the unit as its own cause when its lifetime ends, then kills it.
    #[serde(skip)]
    pub on_lifetime_expired_action: Option<String>,
    pub minimum_range: i32,
    pub sight_clip: i32,
    pub sight_clip_side: i32,
    #[serde(skip)]
    pub sight_range_for_characters: i32,
    pub load_first_hit: bool,
    pub spawn_character: Option<String>,
    pub spawn_character2: Option<String>,
    pub spawn_character3: Option<String>,
    pub spawn_number: i32,
    pub spawn_interval_ms: i32,
    pub spawn_pause_time_ms: i32,
    pub spawn_start_time_ms: i32,
    pub spawn_limit: i32,
    pub destroy_at_limit: bool,
    pub spawn_character_with_deploy: bool,
    pub untargetable_when_spawned: bool,
    pub game_tags_to_set: i64,
    pub mana_collect_amount: i32,
    pub mana_generate_time_ms: i32,
    pub mana_on_death_for_opponent: i32,
    pub mana_on_death: i32,
    pub ignore_buffs: Vec<String>,
    pub shield_hitpoints: i32,
    pub stop_movement_after_ms: i32,
    pub wait_ms: i32,
    pub death_inherit_ignore_list: bool,
    pub spawn_attach: bool,
    pub spawn_max_angle: i32,
    pub spawn_attach_max_rotation: i32,
    #[serde(skip)]
    pub heal_on_morph: bool,
    #[serde(skip)]
    pub morph_time_ms: i32,
    pub charge_range: i32,
    pub charge_speed_multiplier: i32,
    pub damage_special: i32,
    pub keep_charging_after_attack: bool,
    pub jump_enabled: bool,
    pub jump_height: i32,
    pub jump_speed: i32,
    pub kamikaze: bool,
    pub kamikaze_time_ms: i32,
    pub multiple_targets: i32,
    pub all_targets_hit: bool,
    pub unique_multiple_targets: bool,
    pub remember_multiple_targets: bool,
    pub buff_on_damage: Option<String>,
    pub buff_on_damage_time_ms: i32,
    pub group_max_size: i32,
    pub buff_after_hits: Vec<String>,
    pub buff_after_hits_counts: Vec<i32>,
    pub buff_after_hits_times_ms: Vec<i32>,
    pub dash_cooldown: i32,
    pub dash_min_range: i32,
    pub dash_max_range: i32,
    pub dash_damage: i32,
    pub dash_radius: i32,
    pub dash_push_back: i32,
    pub dash_landing_time_ms: i32,
    pub dash_constant_time_ms: i32,
    pub dash_immune_to_damage_time_ms: i32,
    pub dash_to_target_radius: bool,
    pub dash_count: i32,
    pub dash_secondary_range: i32,
    pub back_dash_radius: i32,
    pub target_only_troops: bool,
    pub ignore_targets_with_buff: Option<String>,
    pub deprioritize_targets_with_buff: bool,
    pub hovering: bool,
    pub buff_when_not_attacking: Option<String>,
    pub buff_when_not_attacking_time_ms: i32,
    pub buff_when_not_attacking_use_attack_range: bool,
    pub start_with_buff_when_not_attacking: bool,
    pub starting_buff: Option<String>,
    pub starting_buff_time_ms: i32,
    pub allow_area_damage_when_invisible: bool,
    pub area_effect_on_hit: Option<String>,
    pub keep_target_with_pending_damage: bool,
    pub hides_when_not_attacking: bool,
    pub hide_time_ms: i32,
    pub up_time_ms: i32,
    pub on_appear_action: Option<String>,
    pub on_disappear_action: Option<String>,
    pub ignore_clone: bool,
    pub ignore_resurrect: bool,
    pub occluder: bool,
    pub cloned_version: Option<String>,
    pub reflected_attack_buff: Option<String>,
    pub reflected_attack_buff_duration_ms: i32,
    pub reflected_attack_radius: i32,
    pub reflected_attack_damage: i32,
    pub reflect_attack_crown_tower_damage: i32,
    pub special_range: i32,
    pub special_min_range: i32,
    pub special_load_time_ms: i32,
    pub projectile_special: Option<Arc<ProjectileData>>,
    pub special_ignore_buildings: bool,
    pub unmodelled_columns: Vec<String>,
}

impl UnitData {
    pub fn has_movement_component(&self) -> bool {
        self.speed >= 1
    }

    pub fn has_projectile(&self) -> bool {
        self.projectile.is_some()
    }

    pub fn pushes_on_deploy(&self) -> bool {
        self.spawn_pushback != 0 && self.spawn_pushback_radius != 0
    }

    pub fn may_buff_on_damage(&self) -> bool {
        if self.buff_on_damage.is_some() {
            return true;
        }
        if !self.attack_sequence.replaces_attack() {
            return false;
        }
        self.attack_sequence
            .entries
            .iter()
            .any(|entry| entry.custom_buff_on_damage.is_some())
    }
}
