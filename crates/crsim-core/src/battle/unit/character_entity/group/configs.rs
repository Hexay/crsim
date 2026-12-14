//! The view built from the row (createView) and
//! the speed and targeting configs.

use crate::battle::unit::unit_data::UnitData;
use crate::battle::unit::world_entity::{SIDE_BOTTOM, team};
use crate::pathfinding::grid::lane_assignment;
use crate::pathfinding::grid::tile_map::TileMap;
use crate::pathfinding::grid_entity::GridEntity;
use crate::pathfinding::grid_entity_state as states;
use crate::pathfinding::r#move::movement_state::MovementState;
use crate::pathfinding::r#move::speed_config::SpeedConfig;
use crate::pathfinding::target::targeting_config::TargetingConfig;

pub fn create_view(tile_map: &TileMap, data: &UnitData, name: String, side: i32, x: i32, y: i32) -> GridEntity {
    GridEntity {
        name,
        side,
        collision_radius: data.collision_radius,
        mass: data.mass,
        air: data.air,
        z: data.flying_height,
        building: data.building,
        occludes: data.building,
        occluder: data.occluder,
        movement_component: data.has_movement_component(),
        movement_active: data.has_movement_component(),
        targetable: 1,
        x,
        y,
        lane: lane_assignment::lane(tile_map, x, y, -1, 0),
        state: states::DEPLOYING,
        deploy_countdown: data.deploy_time_ms,
        dir_x: 0,
        // Gotcha: by team, not raw side: the raw form diverges at 123411 t361, 202219 t512.
        dir_y: if team(side) == SIDE_BOTTOM {
            MovementState::DIRECTION_SCALE
        } else {
            -MovementState::DIRECTION_SCALE
        },
        ..GridEntity::default()
    }
}

pub fn speed_config(data: &UnitData) -> SpeedConfig {
    SpeedConfig::for_ground_unit(data.speed)
        .with_charge_multiplier(data.charge_speed_multiplier)
        .with_jump_speed(data.jump_speed)
        .with_spawn_pathfind_speed(data.spawn_pathfind_speed)
        .with_ingame_pathfind(data.ingame_pathfind_speed, data.ingame_pathfind_visible)
}

pub fn targeting_config(data: &UnitData) -> TargetingConfig {
    TargetingConfig {
        config_key: Some(data.name.as_str().into()),
        is_building: data.building,
        target_only_buildings: data.target_only_buildings,
        multiple_targets: data.multiple_targets,
        unique_multiple_targets: data.unique_multiple_targets,
        remember_multiple_targets: data.remember_multiple_targets,
        all_targets_hit: data.all_targets_hit,
        attack_sequence_mode: data.attack_sequence.mode,
        attack_sequence_length: data.attack_sequence.order.len() as i32,
        attack_sequence_step_ids: Some(data.attack_sequence.order.as_slice().into()),
        attack_sequence_entries: Some(data.attack_sequence.targeting_entries().into()),
        has_on_starting_attack_action: data.on_starting_attack_action.is_some(),
        crown_tower_damage_percent: data.crown_tower_damage_percent,
        has_projectile: data.has_projectile(),
        has_special_projectile: data.projectile_special.is_some(),
        area_damage_radius: data.area_damage_radius,
        self_as_aoe_center: data.self_as_aoe_center,
        override_attack_finish_time: data.override_attack_finish_time,
        attack_finish_time: data.attack_finish_time_ms,
        reset_hit_timer_when_no_target: data.reset_hit_timer_when_no_target,
        minimum_range: data.minimum_range,
        sight_clip: data.sight_clip,
        sight_clip_side: data.sight_clip_side,
        sight_range_for_characters: data.sight_range_for_characters,
        load_first_hit: data.load_first_hit,
        keep_charging_after_attack: data.keep_charging_after_attack,
        jump_height: data.jump_height,
        dash_cooldown: data.dash_cooldown,
        dash_min_range: data.dash_min_range,
        dash_max_range: data.dash_max_range,
        dash_landing_time: data.dash_landing_time_ms,
        dash_stops_at_contact: data.dash_to_target_radius,
        dash_count: data.dash_count,
        dash_immune_to_damage_time: data.dash_immune_to_damage_time_ms,
        target_only_troops: data.target_only_troops,
        ignore_targets_with_buff: data.ignore_targets_with_buff.is_some(),
        deprioritize_targets_with_buff: data.deprioritize_targets_with_buff,
        keep_target_with_pending_damage: data.keep_target_with_pending_damage,
        life_time: data.life_time_ms,
        special_range: data.special_range,
        special_min_range: data.special_min_range,
        special_load_time: data.special_load_time_ms,
        special_ignore_buildings: data.special_ignore_buildings,
        ..TargetingConfig::for_unit(
            data.range,
            data.sight_range,
            data.collision_radius,
            data.hit_speed_ms,
            data.load_time_ms,
            data.attacks_ground,
            data.attacks_air,
        )
    }
}
