//! The published columns of one character buff row that the battle reads.

use serde::Serialize;

use crate::pathfinding::combat::rarity_table::RarityTable;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "BuffData", rename_all = "camelCase")]
pub struct BuffData {
    pub name: String,
    pub rarity: RarityTable,
    pub speed_multiplier: i32,
    pub hit_speed_multiplier: i32,
    pub damage_multiplier: i32,
    pub spawn_speed_multiplier: i32,
    pub hit_frequency: i32,
    pub damage_per_second: i32,
    pub crown_tower_damage_per_hit: i32,
    pub crown_tower_damage_percent: i32,
    pub character_crown_tower_damage_percent: i32,
    pub building_damage_percent: i32,
    pub hit_tick_from_source: bool,
    pub attract_percentage: i32,
    pub lateral_push_percentage: i32,
    pub push_mass_factor: i32,
    pub push_speed_factor: i32,
    pub attract_min_angle: i32,
    pub attract_max_angle: i32,
    pub controlled_by_parent: bool,
    pub enable_stacking: bool,
    pub player_specific_buff: bool,
    pub cast_id_specific_buff: bool,
    pub no_effect_to_crown_towers: bool,
    pub ignore_buildings: bool,
    pub death_spawn: Option<String>,
    pub death_spawn_count: i32,
    pub death_spawn_radius: i32,
    pub death_spawn_same_location: bool,
    pub death_spawn_is_enemy: bool,
    pub death_spawn_deploy_delay: bool,
    pub other_buff_death_spawn_allowed: bool,
    pub invisible: bool,
    pub not_cloned: bool,
    pub heal_per_second: i32,
    pub allowed_over_heal_percent: i32,
    pub lock_target: bool,
    pub add_as_individual_buff: bool,
    pub alive_if_true: Option<String>,
    pub damage_reduction: i32,
    pub ignore_push_back: bool,
    pub clone_buff: bool,
    pub attached_inherit_as: Option<String>,
    pub game_tags_to_set: i64,
    pub override_charge_range: i32,
    pub override_projectile: Option<String>,
    pub remove_on_attack: bool,
    pub on_start_action: Option<String>,
    pub on_remove_action: Option<String>,
    pub on_stacked_action: Option<String>,
    pub spawn_object: Option<String>,
    pub spawn_start_time_ms: i32,
    pub spawn_interval_ms: i32,
    pub spawn_limit: i32,
    pub spawn_number: i32,
    pub spawn_pause_time_ms: i32,
    pub spawner_alive_required: bool,
    pub unmodelled_columns: Vec<String>,
    /// Client 17.456's per-hit `Damage`/`Heal` descriptors, in place of the per-second
    /// columns; None for a 16.635 row.
    #[serde(skip)]
    pub per_hit: Option<PerHit>,
}

/// A 17.456 buff's amounts per hit at the card's base level.
#[derive(Clone, Debug, Default)]
pub struct PerHit {
    pub damage: i32,
    pub building_damage: Option<i32>,
    pub tower_damage: i32,
    pub heal: i32,
    pub tower_healing: Option<i32>,
    /// `Damage.Flags` DamagesHidden: its ticks reach a hidden unit (Earthquake on a hidden Tesla).
    pub damages_hidden: bool,
}

impl BuffData {
    /// Whether it deals no damage at all, a tower included.
    pub fn damage_free(&self) -> bool {
        match &self.per_hit {
            Some(p) => p.damage == 0 && p.tower_damage == 0 && p.building_damage.unwrap_or(0) == 0,
            None => self.damage_per_second == 0 && self.crown_tower_damage_per_hit == 0,
        }
    }

    /// Whether it pulls: an area effect applying it pulls with each hit, before applying it.
    pub fn attracts(&self) -> bool {
        self.attract_percentage != 0 || self.lateral_push_percentage != 0
    }
}
