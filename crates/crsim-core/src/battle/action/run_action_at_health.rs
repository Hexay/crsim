//! An action whose run schedules each of its actions once its owner's health falls to that
//! action's percentage.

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
#[serde(tag = "$class", rename = "RunActionAtHealth", rename_all = "camelCase")]
pub struct RunActionAtHealth {
    pub row: ActionRow,
    pub health_percentages: Vec<i32>,
    pub actions: Vec<ActionId>,
}

impl RunActionAtHealth {
    pub fn new(row: ActionRow, health_percentages: Vec<i32>, actions: Vec<ActionId>) -> Self {
        RunActionAtHealth {
            row,
            health_percentages,
            actions,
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
        let has_hp = hit_points(w, holder).is_some();
        let run = Run::RunActionAtHealthRun(Box::default());
        let mut run = ActionInstance::new(w, me, run);
        if self.health_percentages.is_empty()
            || self.actions.len() != self.health_percentages.len()
            || !has_hp
        {
            run.finish();
        }
        Some(run)
    }
}

/// The owner's hit points as `[hit points, maximum]`; None without an owner or hit points.
fn hit_points(w: &BattleWorld, holder: EntityRef) -> Option<[i32; 2]> {
    let owner = action_holder::owner(w, holder)?;
    action_owner::action_hit_points(w, owner).map(|hp| [hp.hit_points, hp.maximum])
}

/// The run `RunActionAtHealth.start` makes; the owner's HitPoints are read through the holder's
/// owner.
#[derive(Clone, Debug, Default)]
pub struct RunActionAtHealthRun {
    pub index: i32,
}

impl RunActionAtHealthRun {
    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let me = instance::action(w, holder, serial);
        let tree = w.tree(me.tree);
        let Action::RunActionAtHealth(a) = tree.get(me.id) else {
            unreachable!("a RunActionAtHealth run's action is a RunActionAtHealth")
        };
        let size = a.health_percentages.len() as i32;
        while self.index < size && self.reached(w, holder, a) {
            let action = me.sibling(a.actions[self.index as usize]);
            action_holder::schedule_caused(w, holder, action, OWN_DELAY, false, Some(holder));
            self.index += 1;
        }
        if self.index >= size {
            instance::finish(w, holder, serial);
        }
    }

    /// The loop's test: the owner's health has fallen to the next action's percentage.
    fn reached(&self, w: &BattleWorld, holder: EntityRef, a: &RunActionAtHealth) -> bool {
        let [hit_points, maximum] =
            hit_points(w, holder).expect("RunActionAtHealth's owner hit points");
        a.health_percentages[self.index as usize] * maximum >= hit_points * 100
    }
}
