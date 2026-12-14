//! A unit's descent from the air: its transition and whole durations, the ground tag on idle,
//! the path reset at the end, its action once on the ground and a clone's landing actions.
//! Its start hands the run to the owner (ActionOwner.airToGround, unit::air_to_ground_run).

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;
use crate::battle::action::battle_action::ActionId;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "AirToGround", rename_all = "camelCase")]
pub struct AirToGround {
    pub row: ActionRow,
    pub transition_duration_ms: i32,
    pub total_duration_ms: i32,
    pub allow_is_ground_tag_on_idle: bool,
    pub reset_path_at_end: bool,
    pub on_ground: Option<ActionId>,
    pub clone_triggers_landing_actions: bool,
}

impl AirToGround {
    pub fn new(
        row: ActionRow,
        transition_duration_ms: i32,
        total_duration_ms: i32,
        allow_is_ground_tag_on_idle: bool,
        reset_path_at_end: bool,
        on_ground: Option<ActionId>,
        clone_triggers_landing_actions: bool,
    ) -> Self {
        AirToGround {
            row,
            transition_duration_ms,
            total_duration_ms,
            allow_is_ground_tag_on_idle,
            reset_path_at_end,
            on_ground,
            clone_triggers_landing_actions,
        }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        holder: EntityRef,
        instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        use crate::battle::action::{action_holder as ah, action_owner as ao};
        let owner = ah::owner(w, holder).expect("an owned holder");
        let phase = ah::holder_mut(w, holder).pass_phase;
        ao::air_to_ground(w, owner, me, phase, instigator)
    }
}
