//! An action that runs its row on the entity that shot its owner.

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
    rename = "RunActionOnShooter",
    rename_all = "camelCase"
)]
pub struct RunActionOnShooter {
    pub row: ActionRow,
    pub action_to_execute: Option<String>,
}

impl RunActionOnShooter {
    pub fn new(row: ActionRow, action_to_execute: Option<String>) -> Self {
        RunActionOnShooter {
            row,
            action_to_execute,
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
        if let Some(action_to_execute) = &self.action_to_execute
            && let Some(owner) = action_holder::owner(w, holder)
        {
            action_owner::run_on_shooter(w, owner, me, action_to_execute);
        }
        None
    }
}
