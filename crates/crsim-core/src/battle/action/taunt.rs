//! A taunt: its resets, falloff, the three durations and the buffs each sets, and whether the
//! buffs leave on death. Its start hands the run to the owner (ActionOwner.taunt).

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_owner;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

/// Built with a struct literal; fields in builder order.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "Taunt", rename_all = "camelCase")]
pub struct Taunt {
    pub row: ActionRow,
    pub resets_on_distance: bool,
    pub reset_on_expiration: bool,
    pub allow_building_retargeting: bool,
    pub falloff_delay_ms: i32,
    pub valid_duration_ms: i32,
    pub valid_target_buff: Option<String>,
    pub invalid_duration_ms: i32,
    pub invalid_target_buff: Option<String>,
    pub crown_tower_duration_ms: i32,
    pub crown_tower_buff: Option<String>,
    pub remove_buff_on_death: bool,
}

impl Taunt {
    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        holder: EntityRef,
        instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let cause = instigator.and_then(|i| action_holder::owner(w, i));
        let forced = cause.and_then(|c| action_owner::area_effect_parent(w, c));
        let owner = action_holder::owner(w, holder);
        let (Some(forced), Some(owner)) = (forced, owner) else {
            return None;
        };
        let phase = action_holder::holder_mut(w, holder).pass_phase;
        action_owner::taunt(w, owner, me, cause, Some(forced), phase)
    }
}
