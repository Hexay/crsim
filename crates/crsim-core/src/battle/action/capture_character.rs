//! A capture: its owner drags the units its filter finds in, holds and hits them.
//! The owner makes the run (`projectile/capture_run.rs`).

use std::sync::Arc;

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;
use crate::battle::filter::game_object_filter::GameObjectFilter;

pub const DEFAULT_HEIGHT_MODIFIER: i32 = -15000;

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "CaptureCharacter$Columns",
    rename_all = "camelCase"
)]
pub struct Columns {
    pub capture_radius: i32,
    pub number_of_units_to_capture: i32,
    pub capture_priority: i32,
    pub capture_drag_time_ms: i32,
    pub hide_distance: i32,
    pub hit_frequency_ms: i32,
    pub damage_per_hit: i32,
    pub drag_delay_ms: i32,
    pub time_paused_when_grabbing_ms: i32,
    pub pull_center_offset_x: i32,
    pub pull_center_offset_y: i32,
    pub capture_cooldown_ms: i32,
    pub height_modifier: i32,
    pub height_modifier_cap: i32,
    pub target_filter: Arc<GameObjectFilter>,
    pub hide_action: Option<String>,
    pub on_first_capture_action: Option<String>,
    pub on_capture_action: Option<String>,
    pub action_on_captured_object: Option<String>,
    pub buff_during_capture: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "CaptureCharacter", rename_all = "camelCase")]
pub struct CaptureCharacter {
    pub row: ActionRow,
    pub columns: Columns,
}

impl CaptureCharacter {
    pub fn new(row: ActionRow, columns: Columns) -> Self {
        CaptureCharacter { row, columns }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        holder: EntityRef,
        _instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        use crate::battle::action::{action_holder as ah, action_owner as ao};
        let owner = ah::owner(w, holder).expect("an owned holder");
        let phase = ah::holder_mut(w, holder).pass_phase;
        ao::capture_character(w, owner, me, phase)
    }
}
