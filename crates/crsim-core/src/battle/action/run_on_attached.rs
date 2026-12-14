//! An action that hands its action to what rides its owner: ActionToRun, by row name, built for
//! each rider it runs on.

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
#[serde(tag = "$class", rename = "RunOnAttached", rename_all = "camelCase")]
pub struct RunOnAttached {
    pub action_to_run: Option<String>,
    pub row: ActionRow,
}

impl RunOnAttached {
    pub fn new(row: ActionRow, action_to_run: Option<String>) -> Self {
        RunOnAttached { action_to_run, row }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        holder: EntityRef,
        instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        if let Some(action_to_run) = &self.action_to_run {
            let owner = action_holder::owner(w, holder).expect("RunOnAttached runs on an owner");
            action_owner::run_on_attached(w, owner, me, action_to_run, instigator);
        }
        None
    }
}
