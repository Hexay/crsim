//! The card configuration columns the entity state visit and its resume helper read
//! (milliseconds, game units).

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StateVisitConfig {
    pub deploy_time_ms: i32,
    pub dash_landing_time_ms: i32,
    pub dash_immune_to_damage_time_ms: i32,
    pub flying_height: i32,
    pub ingame_pathfind_ends_in_deploy: bool,
    pub spawn_pathfind_morph: bool,
    pub on_ingame_pathfind_stop_action: Option<String>,
    pub kamikaze: bool,
    pub king_tower_middle: bool,
    pub neutral_object: bool,
    pub hide_before_first_hit: bool,
    pub hides_when_not_attacking: bool,
    pub deploy_time_affected_by_character_speed: bool,
    pub ability_present: bool,
    pub ability_holds_state: bool,
    pub ability_state_flags: i64,
}

impl StateVisitConfig {
    pub fn for_ground_unit(deploy_time_ms: i32) -> StateVisitConfig {
        StateVisitConfig {
            deploy_time_ms,
            dash_landing_time_ms: 0,
            dash_immune_to_damage_time_ms: 0,
            flying_height: 0,
            ingame_pathfind_ends_in_deploy: false,
            spawn_pathfind_morph: false,
            on_ingame_pathfind_stop_action: None,
            kamikaze: false,
            king_tower_middle: false,
            neutral_object: false,
            hide_before_first_hit: false,
            hides_when_not_attacking: false,
            deploy_time_affected_by_character_speed: false,
            ability_present: false,
            ability_holds_state: false,
            ability_state_flags: 0,
        }
    }

    pub fn with_spawn_pathfind_morph(&self, morph: bool) -> StateVisitConfig {
        StateVisitConfig {
            spawn_pathfind_morph: morph,
            ..self.clone()
        }
    }

    pub fn with_ingame_pathfind_arrival(&self, ends_in_deploy: bool) -> StateVisitConfig {
        StateVisitConfig {
            ingame_pathfind_ends_in_deploy: ends_in_deploy,
            ..self.clone()
        }
    }

    pub fn with_hides_when_not_attacking(&self, hides: bool) -> StateVisitConfig {
        StateVisitConfig {
            hides_when_not_attacking: hides,
            ..self.clone()
        }
    }

    /// The ability does not hold the casting state.
    pub fn with_ability(&self, state_flags: i64) -> StateVisitConfig {
        StateVisitConfig {
            ability_present: true,
            ability_holds_state: false,
            ability_state_flags: state_flags,
            ..self.clone()
        }
    }

    pub fn with_dash(&self, landing_time_ms: i32, immune_time_ms: i32) -> StateVisitConfig {
        StateVisitConfig {
            dash_landing_time_ms: landing_time_ms,
            dash_immune_to_damage_time_ms: immune_time_ms,
            ..self.clone()
        }
    }
}
