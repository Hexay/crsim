//! The evolved Mega Knight's uppercut: a push on its target and an action on the targets.
//! The run is unit/uppercut_run.rs, made by the owner.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_owner;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;
use crate::battle::action::battle_action::ActionId;

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "MegaKnightUppercut",
    rename_all = "camelCase"
)]
pub struct MegaKnightUppercut {
    pub row: ActionRow,
    pub push_back_strength: i32,
    pub push_radius_directional_offset: i32,
    pub distance_proportional_push: bool,
    pub reset_pushback_if_stronger: bool,
    pub dash_follow_up_delay_ms: i32,
    pub reset_avoidance_at_pushback: bool,
    pub only_run_action_on_pushback: bool,
    pub lock_target_after_uppercut: bool,
    pub action_on_targets: Option<ActionId>,
}

impl MegaKnightUppercut {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        row: ActionRow,
        push_back_strength: i32,
        push_radius_directional_offset: i32,
        distance_proportional_push: bool,
        reset_pushback_if_stronger: bool,
        dash_follow_up_delay_ms: i32,
        reset_avoidance_at_pushback: bool,
        only_run_action_on_pushback: bool,
        lock_target_after_uppercut: bool,
        action_on_targets: Option<ActionId>,
    ) -> Self {
        MegaKnightUppercut {
            row,
            push_back_strength,
            push_radius_directional_offset,
            distance_proportional_push,
            reset_pushback_if_stronger,
            dash_follow_up_delay_ms,
            reset_avoidance_at_pushback,
            only_run_action_on_pushback,
            lock_target_after_uppercut,
            action_on_targets,
        }
    }

    /// (start(holder) :122 passes no cause)
    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        holder: EntityRef,
        instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let owner = action_holder::owner(w, holder).expect("MegaKnightUppercut runs on an owner");
        let phase = action_holder::holder_mut(w, holder).pass_phase;
        let cause = instigator.and_then(|i| action_holder::owner(w, i));
        action_owner::uppercut(w, owner, me, phase, cause)
    }
}
