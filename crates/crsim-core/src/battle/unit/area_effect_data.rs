//! The published columns of one area effect row that the battle reads. A modified copy is struct
//! update syntax over a clone.

use serde::Serialize;

use super::area_damage_type::AreaDamageType;
use crate::pathfinding::combat::rarity_table::RarityTable;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "AreaEffectData", rename_all = "camelCase")]
pub struct AreaEffectData {
    pub name: String,
    pub rarity: RarityTable,
    pub life_duration_ms: i32,
    pub radius: i32,
    pub max_radius: i32,
    pub hit_speed_ms: i32,
    pub hit_speed_offset_ms: i32,
    pub damage: i32,
    pub crown_tower_damage_percent: i32,
    pub hits_air: bool,
    pub hits_ground: bool,
    pub only_enemies: bool,
    pub ignore_buildings: bool,
    pub pushback: i32,
    pub pushback_all: bool,
    pub relative_pushback: bool,
    pub continuous_pushback: bool,
    pub maximum_targets: i32,
    pub shared_damage: bool,
    pub on_starting_action: Option<String>,
    pub on_life_time_end_action: Option<String>,
    pub buff: Option<String>,
    pub buff_time_ms: i32,
    pub cap_buff_time_to_area_effect_time: bool,
    pub only_own_troops: bool,
    pub spawn_area_effect_object: Option<String>,
    pub projectile: Option<String>,
    pub hit_biggest_targets: bool,
    pub projectile_start_height: i32,
    pub target_projectiles: bool,
    pub affects_hidden: bool,
    pub controls_buff: bool,
    pub cloning: bool,
    pub on_hit_action: Option<String>,
    pub one_hit_per_target: bool,
    pub on_hit_self_action: Option<String>,
    pub expire_on_trigger: bool,
    pub follows_parent: bool,
    pub follows_target: bool,
    pub deflects_projectiles: bool,
    /// 17.456-only column: the effect ends at its first deflection (craft MFB, Golem_crazy_1).
    #[serde(skip)]
    pub stop_on_deflect: bool,
    pub spawn_character: Option<String>,
    pub spawn_interval_ms: i32,
    pub spawn_initial_delay_ms: i32,
    pub spawn_time_ms: i32,
    pub spawn_max_count: i32,
    pub spawn_min_radius: i32,
    /// Read only by the unshuffled spawner (libg 0x129f7d8, data+0x128).
    #[serde(skip)]
    pub spawn_angle_shift: i32,
    pub spawn_randomize_sequence: bool,
    pub spawn_clones: bool,
    pub stay_after_parent_dies: bool,
    pub link_to_instigator_life: bool,
    pub shaped: bool,
    pub shape_width: i32,
    pub shape_height: i32,
    pub shape_radius: i32,
    pub damage_type: Option<String>,
    pub filter: Option<String>,
    pub filter_hits: bool,
    pub typed_damage: Option<AreaDamageType>,
    pub unmodelled_columns: Vec<String>,
}
