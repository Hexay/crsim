//! An action whose run lasts a flight on the step clock, then schedules its action.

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

const TICK_MS: i32 = 50;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "SoulDrain", rename_all = "camelCase")]
pub struct SoulDrain {
    pub flight_ms: i32,
    pub on_target_reached: Option<ActionId>,
    pub row: ActionRow,
}

impl SoulDrain {
    pub fn new(row: ActionRow, flight_ms: i32, on_target_reached: Option<ActionId>) -> Self {
        SoulDrain {
            flight_ms,
            on_target_reached,
            row,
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
        action_holder::owner(w, holder).expect("a SoulDrain's holder has an owner");
        let clock = IntSupplier::StepTick;
        let end_tick = clock.get_as_int(w) + self.flight_ms / TICK_MS;
        let run = Run::SoulDrainRun(Box::new(SoulDrainRun::new(clock, end_tick)));
        Some(ActionInstance::new(w, me, run))
    }
}

/// `SoulDrain.Run`: the flight until the clock reaches its end tick.
#[derive(Clone, Debug, Default)]
pub struct SoulDrainRun {
    /// The step clock (see `IntSupplier::StepTick`); always Some once made (Option for Default).
    pub clock: Option<IntSupplier>,
    pub end_tick: i32,
}

impl SoulDrainRun {
    pub fn new(clock: IntSupplier, end_tick: i32) -> Self {
        SoulDrainRun {
            clock: Some(clock),
            end_tick,
        }
    }

    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let now = self.clock.as_ref().expect("a SoulDrain run's clock").get_as_int(w);
        if self.end_tick > now {
            return;
        }
        let me = instance::action(w, holder, serial);
        let tree = w.tree(me.tree);
        let Action::SoulDrain(a) = tree.get(me.id) else {
            unreachable!("a SoulDrain run's action is a SoulDrain")
        };
        if let Some(on_target_reached) = a.on_target_reached {
            let context = instance::context(w, holder, serial);
            action_holder::schedule_with_context(
                w,
                holder,
                me.sibling(on_target_reached),
                OWN_DELAY,
                false,
                Some(holder),
                context,
            );
        }
        instance::finish(w, holder, serial);
    }
}
