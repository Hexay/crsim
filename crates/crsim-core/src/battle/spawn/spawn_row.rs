//! A character spawn row's columns.

use std::sync::Arc;

use serde::Serialize;

use crate::battle::action::battle_action::ActionId;
use crate::battle::action::functions::IntSupplier;
use crate::battle::unit::unit_data::UnitData;

pub const SOURCE_LEVEL: i32 = -1;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "SpawnRow", rename_all = "camelCase")]
pub struct SpawnRow {
    pub to_location: bool,
    pub spawn_data: Arc<UnitData>,
    pub spawn_data_clone: Option<Arc<UnitData>>,
    pub count: i32,
    pub spawn_radius: i32,
    pub deploy_time_ms: i32,
    pub spawn_level_index: i32,
    pub use_deploy: bool,
    pub is_enemy: bool,
    pub is_death_spawn: bool,
    pub is_spawn_const_priority: bool,
    pub spawn_pushback: bool,
    pub ignore_effects: bool,
    pub use_morph: bool,
    pub add_to_source_group: bool,
    pub spawn_as_clone: bool,
    pub inherit_prestige_from_parent: bool,
    pub parent_go_as_source: bool,
    pub share_context: bool,
    pub validate_placement_as_building: bool,
    pub action_to_run_on_spawned: Option<ActionId>,
    pub absolute_x: i32,
    pub absolute_y: i32,
    pub relative_x: i32,
    pub relative_y: i32,
    pub mirrored_x: i32,
    pub mirrored_y: i32,
    pub x_position_expression: Option<IntSupplier>,
    pub y_position_expression: Option<IntSupplier>,
    /// 17.456 only (libg 0x11c1b74): OffsetX/OffsetY, turned by the owner's side; 16.635 reads neither.
    #[serde(skip)]
    pub offset_x: i32,
    #[serde(skip)]
    pub offset_y: i32,
}

impl SpawnRow {
    /// `SpawnRow.builder()`: one character at the source's level, a death spawn; every other
    /// column at its default.
    pub fn builder(spawn_data: Arc<UnitData>) -> SpawnRow {
        SpawnRow {
            to_location: false,
            spawn_data,
            spawn_data_clone: None,
            count: 1,
            spawn_radius: 0,
            deploy_time_ms: 0,
            spawn_level_index: SOURCE_LEVEL,
            use_deploy: false,
            is_enemy: false,
            is_death_spawn: true,
            is_spawn_const_priority: false,
            spawn_pushback: false,
            ignore_effects: false,
            use_morph: false,
            add_to_source_group: false,
            spawn_as_clone: false,
            inherit_prestige_from_parent: false,
            parent_go_as_source: false,
            share_context: false,
            validate_placement_as_building: false,
            action_to_run_on_spawned: None,
            absolute_x: 0,
            absolute_y: 0,
            relative_x: 0,
            relative_y: 0,
            mirrored_x: 0,
            mirrored_y: 0,
            x_position_expression: None,
            y_position_expression: None,
            offset_x: 0,
            offset_y: 0,
        }
    }
}
