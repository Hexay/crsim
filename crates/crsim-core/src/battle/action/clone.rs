//! A Clone's action on a unit its hit reached: its cloned action on the unit, then the clone.
//! The struct is named after the action and shadows the `Clone` trait here; derive it by path.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::battle_action::ActionId;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

#[derive(core::clone::Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "Clone", rename_all = "camelCase")]
pub struct Clone {
    pub on_cloned_action: Option<ActionId>,
    pub clone_duration_ms: i32,
    pub row: ActionRow,
}

impl Clone {
    pub const DEFAULT_CLONE_DURATION_MS: i32 = 500;

    pub fn new(row: ActionRow, on_cloned_action: Option<ActionId>, clone_duration_ms: i32) -> Self {
        Clone {
            on_cloned_action,
            clone_duration_ms,
            row,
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
        let owner = ah::owner(w, holder);
        let cause = instigator.and_then(|i| ah::owner(w, i));
        let owner = owner?;
        if !ao::may_be_cloned(w, owner, cause) {
            return None;
        }
        if let Some(on_cloned) = self.on_cloned_action {
            ah::schedule_caused(w, holder, me.sibling(on_cloned), ah::OWN_DELAY, false, instigator);
        }
        ao::make_clone(w, owner, cause, me);
        None
    }
}
