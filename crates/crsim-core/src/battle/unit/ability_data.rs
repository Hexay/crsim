//! A unit's ability row as the battle reads it.

use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "AbilityData", rename_all = "camelCase")]
pub struct AbilityData {
    pub name: String,
    pub cast_time_ms: i32,
    pub trigger_delay_ms: i32,
    pub keep_current_target: bool,
    pub champion: bool,
    pub on_activation_action: Option<String>,
    pub buff: Option<String>,
    pub buff_time_ms: i32,
    pub mana_cost: i32,
    pub refund_window_ms: i32,
    pub refund_until_delivered: bool,
    /// Client 17.456: the cost stays at stake until every group
    /// member the cast reached delivers; a member leaving before then refuses.
    #[serde(skip)]
    pub refund_until_group_delivered: bool,
    pub cooldown_ms: i32,
    pub max_charges: i32,
    pub dash_range: i32,
    pub pending_buff: Option<String>,
    pub switch_lanes: bool,
    pub activation_spawn_character: Option<String>,
    pub area_effect_object: Option<String>,
    pub ability_state_duration_ms: i32,
    pub game_tags_while_ability_active: i64,
    pub resurrect_base_count: i32,
    pub resurrect_enemies: bool,
    pub resurrect_own_troops: bool,
    pub spawn_limit: i32,
    pub souls_from_deaths: bool,
    pub resurrect_charges_expression: Option<String>,
    pub spawn_count_reset_action: Option<String>,
    /// Client 17.456: see character_entity/ability/cast_orientation.rs.
    #[serde(skip)]
    pub cast_orientation: Option<String>,
    pub unmodelled_columns: Vec<String>,
}
