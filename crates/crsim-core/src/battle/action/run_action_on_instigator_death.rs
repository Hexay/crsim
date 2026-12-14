//! An action that waits for what caused it to leave the battle, then runs its action.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::action_instance::{self as instance, ActionInstance};
use crate::battle::action::action_owner;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::action_run::Run;
use crate::battle::action::battle_action::{Action, ActionId};
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "RunActionOnInstigatorDeath", rename_all = "camelCase")]
pub struct RunActionOnInstigatorDeath {
    pub action_to_run: ActionId,
    pub row: ActionRow,
}

impl RunActionOnInstigatorDeath {
    pub fn new(row: ActionRow, action_to_run: ActionId) -> Self {
        RunActionOnInstigatorDeath { action_to_run, row }
    }

    /// (start(ActionHolder holder) :44 refuses a run with no cause)
    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        _holder: EntityRef,
        instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let Some(instigator) = instigator else {
            crate::refuse!("{} runs with no cause, not modelled", self.row.name)
        };
        let owner = action_holder::owner(w, instigator).expect("the cause's owner");
        let run = RunActionOnInstigatorDeathRun::new(action_owner::action_id(w, owner));
        Some(ActionInstance::new(w, me, Run::RunActionOnInstigatorDeathRun(Box::new(run))))
    }
}

/// `RunActionOnInstigatorDeath.Run`: waits for the cause's id to leave the battle.
#[derive(Clone, Debug, Default)]
pub struct RunActionOnInstigatorDeathRun {
    pub instigator_id: i32,
}

impl RunActionOnInstigatorDeathRun {
    pub fn new(instigator_id: i32) -> Self {
        RunActionOnInstigatorDeathRun { instigator_id }
    }

    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let owner = action_holder::owner(w, holder).expect("the holder's owner");
        if action_owner::live_object(w, owner, self.instigator_id) {
            return;
        }
        let me = instance::action(w, holder, serial);
        let tree = w.tree(me.tree);
        let Action::RunActionOnInstigatorDeath(a) = tree.get(me.id) else {
            unreachable!("a RunActionOnInstigatorDeath run's action is a RunActionOnInstigatorDeath")
        };
        let to_run = me.sibling(a.action_to_run);
        action_owner::instigator_gone(w, owner, me, Some(to_run));
        action_holder::schedule_caused(w, holder, to_run, OWN_DELAY, false, Some(holder));
        instance::finish(w, holder, serial);
    }
}
