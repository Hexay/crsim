//! A unit's flight from the ground and back: its height, durations, path resets, the tags of each
//! state and the actions at the top, as it descends and on the ground.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;
use crate::battle::action::battle_action::ActionId;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "GroundToAir", rename_all = "camelCase")]
pub struct GroundToAir {
    pub row: ActionRow,
    pub flying_height: i32,
    pub transition_duration_ms: i32,
    pub total_duration_ms: i32,
    pub reset_path_in_air: bool,
    pub reset_path_when_back_to_ground: bool,
    pub to_air_tags: i64,
    pub on_air_tags: i64,
    pub to_ground_tags: i64,
    pub on_fly_height_reached: Option<ActionId>,
    pub on_start_descending: Option<ActionId>,
    pub on_ground: Option<ActionId>,
}

impl GroundToAir {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        row: ActionRow,
        flying_height: i32,
        transition_duration_ms: i32,
        total_duration_ms: i32,
        reset_path_in_air: bool,
        reset_path_when_back_to_ground: bool,
        to_air_tags: i64,
        on_air_tags: i64,
        to_ground_tags: i64,
        on_fly_height_reached: Option<ActionId>,
        on_start_descending: Option<ActionId>,
        on_ground: Option<ActionId>,
    ) -> Self {
        GroundToAir {
            row,
            flying_height,
            transition_duration_ms,
            total_duration_ms,
            reset_path_in_air,
            reset_path_when_back_to_ground,
            to_air_tags,
            on_air_tags,
            to_ground_tags,
            on_fly_height_reached,
            on_start_descending,
            on_ground,
        }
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
        ao::ground_to_air(w, owner, me, phase)
    }
}
