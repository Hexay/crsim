//! The card columns the movement visit, the follower and the displacement read. `Default` is
//! `forGroundUnit()`: every value zero, false or absent, as a Knight carries.

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MovementConfig {
    pub spawn_angle_shift: i32,
    pub spawn_max_angle: i32,
    pub spawn_attach_max_rotation: i32,
    pub spawn_radius: i32,
    pub flying_height: i32,
    pub fly_direct_paths: bool,
    pub charge_range: i32,
    pub on_start_charging_action: Option<String>,
    pub attack_pushback_end_action: Option<String>,
    pub jump_enabled: bool,
    pub jump_height: i32,
    pub dash_constant_time: i32,
    pub stop_movement_after_ms: i32,
    pub wait_ms: i32,
    pub spawn_pathfind_speed: i32,
    pub ingame_pathfind_speed: i32,
    pub enters_water_while_spawn_pathfinding: bool,
    pub hovering: bool,
}

impl MovementConfig {
    pub fn for_ground_unit() -> Self {
        MovementConfig::for_ground_unit_pausing(0, 0)
    }

    pub fn for_rider(
        spawn_angle_shift: i32,
        spawn_max_angle: i32,
        spawn_attach_max_rotation: i32,
        flying_height: i32,
    ) -> Self {
        MovementConfig {
            spawn_angle_shift,
            spawn_max_angle,
            spawn_attach_max_rotation,
            flying_height,
            ..MovementConfig::default()
        }
    }

    pub fn for_parent(spawn_radius: i32) -> Self {
        MovementConfig {
            spawn_radius,
            ..MovementConfig::default()
        }
    }

    pub fn for_ground_unit_pausing(stop_movement_after_ms: i32, wait_ms: i32) -> Self {
        MovementConfig {
            stop_movement_after_ms,
            wait_ms,
            ..MovementConfig::default()
        }
    }

    pub fn with_charge(&self, range: i32) -> Self {
        MovementConfig {
            charge_range: range,
            ..self.clone()
        }
    }

    pub fn with_dash_constant_time(&self, constant_time: i32) -> Self {
        MovementConfig {
            dash_constant_time: constant_time,
            ..self.clone()
        }
    }

    pub fn with_jump(&self, enabled: bool, height: i32) -> Self {
        MovementConfig {
            jump_enabled: enabled,
            jump_height: height,
            ..self.clone()
        }
    }

    pub fn with_spawn_pathfind_speed(&self, speed: i32) -> Self {
        MovementConfig {
            spawn_pathfind_speed: speed,
            ..self.clone()
        }
    }

    pub fn with_ingame_pathfind_speed(&self, speed: i32) -> Self {
        MovementConfig {
            ingame_pathfind_speed: speed,
            ..self.clone()
        }
    }

    pub fn with_enters_water_while_spawn_pathfinding(&self, enters: bool) -> Self {
        MovementConfig {
            enters_water_while_spawn_pathfinding: enters,
            ..self.clone()
        }
    }

    pub fn with_hovering(&self, hovers: bool) -> Self {
        MovementConfig {
            hovering: hovers,
            ..self.clone()
        }
    }

    pub fn with_flight(&self, height: i32, direct_paths: bool) -> Self {
        MovementConfig {
            flying_height: height,
            fly_direct_paths: direct_paths,
            ..self.clone()
        }
    }
}
