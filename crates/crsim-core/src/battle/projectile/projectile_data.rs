//! The published columns of one projectile row that the battle reads, unconverted: distances in
//! game units, times in whole milliseconds, speed in game units per 50 ms step.

use std::sync::Arc;

use serde::Serialize;

use crate::pathfinding::combat::rarity_table::RarityTable;
use crate::pathfinding::combat::scaling_mode::ScalingMode;
use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::pathfinding::combat::packed_level;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "ProjectileData", rename_all = "camelCase")]
pub struct ProjectileData {
    pub name: String,
    pub rarity: RarityTable,
    pub speed: i32,
    pub gravity: i32,
    pub homing: bool,
    pub homing_time_ms: i32,
    pub homing_min_distance: i32,
    pub damage: i32,
    pub crown_tower_damage_percent: i32,
    pub damage_mode: ScalingMode,
    pub radius: i32,
    pub aoe_to_air: bool,
    pub aoe_to_ground: bool,
    pub only_enemies: bool,
    pub projectile_radius: i32,
    pub projectile_range: i32,
    pub check_collisions: bool,
    pub consider_z_distance: bool,
    pub always_apply_pushback: bool,
    pub min_distance: i32,
    pub circle_scatter: bool,
    pub line_scatter: bool,
    pub pushback: i32,
    pub spawn_character: Option<String>,
    pub spawn_character_count: i32,
    pub spawn_character_deploy_time_ms: i32,
    pub deflected_character_spawn: Option<String>,
    pub spawn_const_priority: bool,
    pub radius_y: i32,
    pub projectile_radius_y: i32,
    pub projectile_start_extra_radius: i32,
    pub pushback_all: bool,
    pub spawn_projectile: Option<String>,
    pub on_starting_action: Option<String>,
    pub spawn_chain: i32,
    pub chain_is_new_projectile: bool,
    pub constant_height: i32,
    pub target_buff: Option<String>,
    pub apply_buff_before_damage: bool,
    pub apply_buff_even_if_immune_to_damage: bool,
    pub buff_time_ms: i32,
    pub buff_time_increase_per_level: i32,
    pub maximum_targets: i32,
    pub only_own_troops: bool,
    pub spawn_count: i32,
    pub spawn_radius: i32,
    pub chained_hit_radius: i32,
    pub chained_hit_count: i32,
    pub pingpong_visual_time_ms: i32,
    pub random_delay_ms: i32,
    pub on_hit_target_action: Option<String>,
    pub on_target_reached_action: Option<String>,
    pub spawn_area_effect_object: Option<String>,
    /// The spawned area effect follows the projectile and is made on its first flight visit.
    #[serde(skip)]
    pub flight_area_effect: bool,
    pub ignore_reflected_attack: bool,
    pub drag_back_speed: i32,
    pub drag_self_speed: i32,
    pub drag_margin: i32,
    pub drag_back_as_attractor: bool,
    pub allow_reset_target: bool,
    pub deflect_behaviour: i32,
    pub deflect_radius: i32,
    pub deflect_group: bool,
    pub action_on_deflector: Option<String>,
    pub custom_deflect_action: Option<String>,
    pub use_custom_movement: bool,
    pub spawn_axis_y: bool,
    pub initial_collision_check_filter: Option<Arc<GameObjectFilter>>,
    pub unmodelled_columns: Vec<String>,
}

impl ProjectileData {
    /// A projectile no deflecting area effect turns around.
    pub const NO_DEFLECT: i32 = 1;
    /// Sent on along its path rather than back at its source.
    pub const INVERT_DIRECTION: i32 = 2;
    /// Measured only at its target's point.
    pub const CHECK_ONLY_TARGET_POSITION: i32 = 4;
    /// Takes a spell's share of a crown tower deflected.
    pub const USE_SPELLS_TOWER_DAMAGE_MUL: i32 = 8;
    /// Measured on the ground plane, its height left out.
    pub const IGNORE_HEIGHT: i32 = 0x10;

    /// Flies to a point and hits what it passes, rather than to a target; keeps its start height
    /// as its aim height.
    pub fn homing_like(&self) -> bool {
        if self.projectile_radius < 1 {
            return false;
        }
        if !self.homing && self.projectile_range > 0 {
            return true;
        }
        self.check_collisions || self.circle_scatter
    }

    /// Only deals its damage and push.
    pub fn deals_only_damage(&self) -> bool {
        self.spawn_character.is_none() && self.deals_damage_or_spawns_characters()
    }

    /// Deals its damage and push and at most spawns characters at its impact.
    pub fn deals_damage_or_spawns_characters(&self) -> bool {
        self.deflected_character_spawn.is_none()
            && self.spawn_projectile.is_none()
            && self.spawn_area_effect_object.is_none()
            && self.on_starting_action.is_none()
            && self.on_hit_target_action.is_none()
            && self.on_target_reached_action.is_none()
            && self.action_on_deflector.is_none()
            && self.custom_deflect_action.is_none()
            && self.target_buff.is_none()
            && self.chained_hit_count == 0
    }

    /// The target buff's time at a packed level: the first level's plus the increase per step.
    pub fn buff_time(&self, packed_level: i32) -> i32 {
        self.buff_time_increase_per_level * packed_level::steps(packed_level) + self.buff_time_ms
    }
}
