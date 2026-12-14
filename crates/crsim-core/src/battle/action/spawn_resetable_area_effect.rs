//! An area effect at an offset from its owner that a second start resets, and how long it stays
//! once its owner dies (-1 for no cut).
//! The run (unit/resetable_area_effect_run.rs) is made by the owner.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_owner;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "SpawnResetableAreaEffect",
    rename_all = "camelCase"
)]
pub struct SpawnResetableAreaEffect {
    pub row: ActionRow,
    pub area_effect: String,
    pub offset_x: i32,
    pub offset_y: i32,
    pub stay_alive_after_parent_dies_ms: i32,
}

impl SpawnResetableAreaEffect {
    pub fn new(
        row: ActionRow,
        area_effect: String,
        offset_x: i32,
        offset_y: i32,
        stay_alive_after_parent_dies_ms: i32,
    ) -> Self {
        SpawnResetableAreaEffect {
            row,
            area_effect,
            offset_x,
            offset_y,
            stay_alive_after_parent_dies_ms,
        }
    }

    /// (start(ActionHolder) :64 passes no cause)
    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        holder: EntityRef,
        instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let owner =
            action_holder::owner(w, holder).expect("SpawnResetableAreaEffect runs on an owner");
        let phase = action_holder::holder_mut(w, holder).pass_phase;
        let cause = instigator.and_then(|i| action_holder::owner(w, i));
        action_owner::resetable_area_effect(w, owner, me, phase, cause)
    }
}
