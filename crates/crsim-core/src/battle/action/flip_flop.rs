//! An action whose run turns on once its condition has held for its activation time and off once
//! it has not for its deactivation time, scheduling an action at each turn.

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
#[serde(tag = "$class", rename = "FlipFlop", rename_all = "camelCase")]
pub struct FlipFlop {
    pub row: ActionRow,
    pub condition: Option<IntSupplier>,
    pub activation_ms: i32,
    pub deactivation_ms: i32,
    pub on_activated: Option<ActionId>,
    pub on_deactivated: Option<ActionId>,
}

impl FlipFlop {
    pub fn new(
        row: ActionRow,
        condition: Option<IntSupplier>,
        activation_ms: i32,
        deactivation_ms: i32,
        on_activated: Option<ActionId>,
        on_deactivated: Option<ActionId>,
    ) -> Self {
        FlipFlop {
            row,
            condition,
            activation_ms,
            deactivation_ms,
            on_activated,
            on_deactivated,
        }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        _holder: EntityRef,
        _instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let run = Run::FlipFlopRun(Box::default());
        Some(ActionInstance::new(w, me, run))
    }
}

const STEP_MS: i32 = 50;

/// `FlipFlop.Run`.
#[derive(Clone, Debug, Default)]
pub struct FlipFlopRun {
    pub active: bool,
    pub timer_ms: i32,
}

impl FlipFlopRun {
    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let me = instance::action(w, holder, serial);
        let tree = w.tree(me.tree);
        let Action::FlipFlop(a) = tree.get(me.id) else {
            unreachable!("a FlipFlop run's action is a FlipFlop")
        };
        let holds = match &a.condition {
            Some(c) => c.get_as_int(w) != 0,
            None => false,
        };
        if holds == self.active {
            self.timer_ms = 0;
            return;
        }
        self.timer_ms += STEP_MS;
        if self.timer_ms >= (if self.active { a.deactivation_ms } else { a.activation_ms }) {
            self.active = !self.active;
            self.timer_ms = 0;
            let turned = if self.active { a.on_activated } else { a.on_deactivated };
            if let Some(turned) = turned {
                action_holder::schedule(w, holder, me.sibling(turned), OWN_DELAY);
            }
        }
    }
}
