//! An action whose run waits for its condition, then schedules its action and ends.
//! Split: wait_to_activate/tests.rs holds ActionHolderTest's WithDuration/WaitToActivate cases.

#[cfg(test)]
pub(crate) mod tests;

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::action_instance::{self as instance, ActionInstance};
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::action_run::Run;
use crate::battle::action::battle_action::{Action, ActionId};
use crate::battle::action::functions::IntSupplier;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "WaitToActivate", rename_all = "camelCase")]
pub struct WaitToActivate {
    pub row: ActionRow,
    pub condition: Option<IntSupplier>,
    pub on_activate_action: Option<ActionId>,
}

impl WaitToActivate {
    pub fn new(
        row: ActionRow,
        condition: Option<IntSupplier>,
        on_activate_action: Option<ActionId>,
    ) -> Self {
        WaitToActivate {
            row,
            condition,
            on_activate_action,
        }
    }

    pub fn with_condition(
        name: &str,
        condition: IntSupplier,
        on_activate_action: Option<ActionId>,
        tags: i64,
    ) -> Self {
        let mut row = ActionRow::builder(name);
        row.tags = tags;
        Self::new(row, Some(condition), on_activate_action)
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        _holder: EntityRef,
        _instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let run = Run::WaitToActivateRun(Box::default());
        Some(ActionInstance::new(w, me, run))
    }
}

/// The anonymous run of `WaitToActivate.start` :60; its condition and action are the row's.
#[derive(Clone, Debug, Default)]
pub struct WaitToActivateRun;

impl WaitToActivateRun {
    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let me = instance::action(w, holder, serial);
        let tree = w.tree(me.tree);
        let Action::WaitToActivate(a) = tree.get(me.id) else {
            unreachable!("a WaitToActivate run's action is a WaitToActivate")
        };
        if let Some(condition) = &a.condition
            && condition.get_as_int(w) != 0
        {
            if let Some(on_activate) = a.on_activate_action {
                let context = instance::context(w, holder, serial);
                action_holder::schedule_with_context(
                    w,
                    holder,
                    me.sibling(on_activate),
                    OWN_DELAY,
                    false,
                    Some(holder),
                    context,
                );
            }
            instance::finish(w, holder, serial);
        }
    }
}
