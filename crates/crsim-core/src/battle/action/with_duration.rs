//! An action whose run lasts its duration, counted in thousandths of a millisecond.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_instance::{self as instance, ActionInstance};
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::action_run::Run;
use crate::battle::action::battle_action::{Action, ActionId};
use crate::battle::action::counting_run::CountingRun;
use crate::battle::action::functions::IntSupplier;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

const STEP: i32 = 50_000;
const PER_PERCENT: i32 = 500;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "WithDuration", rename_all = "camelCase")]
pub struct WithDuration {
    pub row: ActionRow,
    pub duration_ms: i32,
    pub affected_by_hit_speed: bool,
    pub hit_speed_percent: Option<IntSupplier>,
    pub reset_timer_if_singleton: bool,
}

impl WithDuration {
    pub fn new(
        row: ActionRow,
        duration_ms: i32,
        affected_by_hit_speed: bool,
        hit_speed_percent: Option<IntSupplier>,
        reset_timer_if_singleton: bool,
    ) -> Self {
        WithDuration {
            row,
            duration_ms,
            affected_by_hit_speed,
            hit_speed_percent,
            reset_timer_if_singleton,
        }
    }

    /// (`nextAction` an id in the tree the action is pushed into)
    pub fn named(name: &str, duration_ms: i32, tags: i64, next_action: Option<ActionId>) -> Self {
        let mut row = ActionRow::builder(name);
        row.tags = tags;
        row.next_action = next_action;
        Self::new(row, duration_ms, false, Some(IntSupplier::Const(100)), false)
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        _holder: EntityRef,
        _instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let run = Run::WithDurationRun(Box::new(WithDurationRun::new()));
        Some(ActionInstance::new(w, me, run))
    }
}

/// `WithDuration.Run`: counts up to the duration, in thousandths of a millisecond.
#[derive(Clone, Debug, Default)]
pub struct WithDurationRun {
    pub counter: i64,
}

impl WithDurationRun {
    pub fn new() -> Self {
        WithDurationRun { counter: 0 }
    }

    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let me = instance::action(w, holder, serial);
        let tree = w.tree(me.tree);
        let a = row(&tree, me);
        if self.counter >= i64::from(a.duration_ms) * 1000 {
            instance::finish(w, holder, serial);
        } else {
            self.counter += if a.affected_by_hit_speed {
                let percent = a
                    .hit_speed_percent
                    .as_ref()
                    .expect("WithDuration's hit speed percent")
                    .get_as_int(w);
                i64::from(percent) * i64::from(PER_PERCENT)
            } else {
                i64::from(STEP)
            };
        }
    }

    pub fn retrigger(
        &mut self,
        w: &mut BattleWorld,
        holder: EntityRef,
        serial: u32,
        _instigator: Option<EntityRef>,
    ) {
        let me = instance::action(w, holder, serial);
        if row(&w.tree(me.tree), me).reset_timer_if_singleton {
            self.counter = 0;
        }
    }
}

fn row(tree: &crate::battle::action::battle_action::ActionTree, me: ActionRef) -> &WithDuration {
    let Action::WithDuration(a) = tree.get(me.id) else {
        unreachable!("a WithDuration run's action is a WithDuration")
    };
    a
}

impl CountingRun for WithDurationRun {
    fn counter(&self) -> i64 {
        self.counter
    }
}
