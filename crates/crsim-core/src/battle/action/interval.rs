//! An action whose run schedules its action every interval, at its rate, paused while its owner
//! holds a pause tag.
//! Split: interval/tests.rs holds ActionContextTest's Interval case.

#[cfg(test)]
mod tests;
use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::action_instance::{self as instance, ActionInstance};
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::action_run::Run;
use crate::battle::action::battle_action::{Action, ActionId};
use crate::battle::action::counting_run::CountingRun;
use crate::battle::action::functions::{IntSupplier, LongSupplier};
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

pub const USUAL_RATE: i32 = 100;
pub const NO_LIMIT: i32 = -1;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "Interval", rename_all = "camelCase")]
pub struct Interval {
    pub row: ActionRow,
    pub interval_ms: i32,
    pub start_counter_ms: i32,
    pub action: Option<ActionId>,
    pub pause_mask: i64,
    pub owner_tags: Option<LongSupplier>,
    pub rate_percent: Option<IntSupplier>,
    pub max_repetitions: i32,
}

impl Interval {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        row: ActionRow,
        interval_ms: i32,
        start_counter_ms: i32,
        action: Option<ActionId>,
        pause_mask: i64,
        owner_tags: Option<LongSupplier>,
        rate_percent: Option<IntSupplier>,
        max_repetitions: i32,
    ) -> Self {
        Interval {
            row,
            interval_ms,
            start_counter_ms,
            action,
            pause_mask,
            owner_tags,
            rate_percent,
            max_repetitions,
        }
    }

    pub fn unlimited(
        row: ActionRow,
        interval_ms: i32,
        start_counter_ms: i32,
        action: Option<ActionId>,
        pause_mask: i64,
        owner_tags: Option<LongSupplier>,
        rate_percent: Option<IntSupplier>,
    ) -> Self {
        Interval::new(
            row,
            interval_ms,
            start_counter_ms,
            action,
            pause_mask,
            owner_tags,
            rate_percent,
            NO_LIMIT,
        )
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        _holder: EntityRef,
        _instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let run = Run::IntervalRun(Box::new(IntervalRun::new(self.start_counter_ms)));
        Some(ActionInstance::new(w, me, run))
    }
}

/// `Interval.Run` (a `CountingRun`).
#[derive(Clone, Debug, Default)]
pub struct IntervalRun {
    pub counter: i32,
    pub repetitions: i32,
}

impl IntervalRun {
    pub fn new(start_counter_ms: i32) -> Self {
        IntervalRun {
            counter: start_counter_ms,
            repetitions: 0,
        }
    }

    pub fn counter(&self) -> i64 {
        i64::from(self.counter)
    }

    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let me = instance::action(w, holder, serial);
        let tree = w.tree(me.tree);
        let Action::Interval(a) = tree.get(me.id) else {
            unreachable!("an Interval run's action is an Interval")
        };
        let owner_tags = a.owner_tags.as_ref().expect("Interval's owner tags");
        if (owner_tags.get_as_long(w) & a.pause_mask) != 0 {
            return;
        }
        if a.max_repetitions != NO_LIMIT && self.repetitions >= a.max_repetitions {
            instance::finish(w, holder, serial);
            return;
        }
        let rate = a
            .rate_percent
            .as_ref()
            .expect("Interval's rate percent")
            .get_as_int(w);
        if rate < 1 {
            return;
        }
        self.counter -= rate / 2;
        if self.counter <= 0 {
            self.counter += a.interval_ms;
            if let Some(action) = a.action {
                let context = instance::context(w, holder, serial);
                action_holder::schedule_with_context(
                    w,
                    holder,
                    me.sibling(action),
                    OWN_DELAY,
                    false,
                    Some(holder),
                    context,
                );
            }
            self.repetitions += 1;
        }
    }
}

impl CountingRun for IntervalRun {
    fn counter(&self) -> i64 {
        IntervalRun::counter(self)
    }
}
