//! An action that schedules its row on the holder of its cause, built for that entity, its own
//! owner the cause of that one.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::data::client_17_456;
use crate::battle::unit::world_entity;
use crate::battle::action::action_owner;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::projectile::projectile_entity as pr;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "RunOnInstigator", rename_all = "camelCase")]
pub struct RunOnInstigator {
    pub row: ActionRow,
    /// The name of the row run on the cause, or None for none.
    pub action_to_execute: Option<String>,
}

impl RunOnInstigator {
    pub fn new(row: ActionRow, action_to_execute: Option<String>) -> Self {
        RunOnInstigator {
            row,
            action_to_execute,
        }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        holder: EntityRef,
        instigator: Option<EntityRef>,
        context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        if let Some(instigator) = instigator
            && let Some(action_to_execute) = &self.action_to_execute
        {
            let Some(cause) = action_holder::owner(w, instigator) else {
                crate::refuse!(
                    "{} hands {} to a cause with no owner, not modelled",
                    self.row.name,
                    action_to_execute
                );
            };
            let carried = context.filter(|_| {
                (w.as_we(cause).is_some() || matches!(w.slot(cause), Slot::Projectile(_)))
                    && client_17_456::plays(w.records().tables().version())
            });
            match carried {
                Some(context) => run_in_context(w, cause, action_to_execute, holder, context),
                None => action_owner::run_from_instigated(w, cause, me, action_to_execute, holder),
            }
        }
        None
    }
}

/// 17.456: an arena entity or a projectile runs the row in the hander's context (recorded
/// battles: Miner_2026_damage reads the group's #MinerDamage; GoblinMachine_crazy_2's rocket
/// writes #targetX/#targetY for the minis). Other causes are not established and keep the
/// default run.
fn run_in_context(w: &mut BattleWorld, cause: EntityRef, name: &str, holder: EntityRef, context: ContextRef) {
    let (built, target) = if matches!(w.slot(cause), Slot::Projectile(_)) {
        let built = pr::build_own(w, cause, name);
        (built, pr::action_holder(w, cause))
    } else {
        let built = world_entity::build_action(w, cause, name);
        (built, world_entity::action_holder(w, cause))
    };
    action_holder::schedule_with_context(w, target, built, OWN_DELAY, false, Some(holder), Some(context));
}
