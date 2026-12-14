//! Client 17.456: an action whose run hears the enemy's card plays and runs its action on
//! each (the BarbarianKing's Rage quest). Its ForceStopIfTrue ends it through the holder's run pass.

#[cfg(test)]
mod tests;

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::action_run::Run;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

/// The one AcceptedOwners value a native defines.
pub const ENEMY_ONLY: &str = "EnemyOnly";

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "RunOnCardDeploy", rename_all = "camelCase")]
pub struct RunOnCardDeploy {
    pub row: ActionRow,
    pub action: String,
}

impl RunOnCardDeploy {
    pub fn new(row: ActionRow, action: String) -> Self {
        RunOnCardDeploy { row, action }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        _holder: EntityRef,
        _instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        Some(ActionInstance::new(w, me, Run::RunOnCardDeployRun))
    }

    /// The action a play by `side` runs: any card a seat of the other team plays.
    pub fn hear(&self, owner_side: i32, side: i32) -> Option<&str> {
        ((side & 1) != (owner_side & 1)).then_some(self.action.as_str())
    }
}
