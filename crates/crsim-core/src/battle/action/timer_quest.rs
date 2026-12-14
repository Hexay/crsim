//! A timer that counts out its intervals, scheduling its action at each.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::action_instance::{self as instance, ActionInstance};
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::action_run::Run;
use crate::battle::action::battle_action::{Action, ActionId};
use crate::battle::action::counting_run::CountingRun;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;
use crate::battle::action::functions::{IntSupplier, IntUnaryOperator};
use crate::battle::data::failure::{Built, Failure};

pub const DEFAULT_INTERVAL_MS: i32 = 1000;
const STEP_MS: i32 = 50;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "TimerQuest", rename_all = "camelCase")]
pub struct TimerQuest {
    pub row: ActionRow,
    pub intervals_ms: Vec<i32>,
    pub start_at_ms: i32,
    pub start_delay_ms: i32,
    pub max_resets: i32,
    pub upgrade_if: Option<IntSupplier>,
    pub upgrade_amounts_ms: Vec<i32>,
    pub on_interval_reached: Option<ActionId>,
    pub hit_speed: IntUnaryOperator,
}

impl TimerQuest {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        row: ActionRow,
        intervals_ms: Vec<i32>,
        start_at_ms: i32,
        start_delay_ms: i32,
        max_resets: i32,
        upgrade_if: Option<IntSupplier>,
        upgrade_amounts_ms: Vec<i32>,
        on_interval_reached: Option<ActionId>,
        hit_speed: IntUnaryOperator,
    ) -> Built<Self> {
        if intervals_ms.len() > 1 && i64::from(max_resets) > intervals_ms.len() as i64 {
            return Err(Failure::unsupported(format!(
                "{} counts out more intervals than it lists, which reads past them",
                row.name
            )));
        }
        if upgrade_amounts_ms.len() > 1 && i64::from(max_resets) > upgrade_amounts_ms.len() as i64 {
            return Err(Failure::unsupported(format!(
                "{} counts out more intervals than it lists upgrades, which reads past them",
                row.name
            )));
        }
        let intervals_ms = if intervals_ms.is_empty() {
            vec![DEFAULT_INTERVAL_MS]
        } else {
            intervals_ms
        };
        // The game's loader lists one amount of 0 for a row that lists none.
        let upgrade_amounts_ms = if upgrade_amounts_ms.is_empty() {
            vec![0]
        } else {
            upgrade_amounts_ms
        };
        Ok(TimerQuest {
            row,
            intervals_ms,
            start_at_ms,
            start_delay_ms,
            max_resets,
            upgrade_if,
            upgrade_amounts_ms,
            on_interval_reached,
            hit_speed,
        })
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        _holder: EntityRef,
        _instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let run = Run::TimerQuestRun(Box::new(TimerQuestRun::new(self)));
        Some(ActionInstance::new(w, me, run))
    }
}

/// Its action is the TimerQuest it counts.
#[derive(Clone, Debug, Default)]
pub struct TimerQuestRun {
    pub progress: i32,
    pub delay: i32,
    pub done: i32,
}

impl TimerQuestRun {
    pub fn new(quest: &TimerQuest) -> Self {
        TimerQuestRun {
            progress: quest.start_at_ms.max(0),
            delay: quest.start_delay_ms,
            done: 0,
        }
    }

    pub fn counter(&self) -> i64 {
        i64::from(self.progress)
    }

    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        if self.delay >= 1 {
            self.delay -= STEP_MS;
            return;
        }
        let me = instance::action(w, holder, serial);
        let tree = w.tree(me.tree);
        let Action::TimerQuest(quest) = tree.get(me.id) else {
            unreachable!("a TimerQuest run's action is a TimerQuest")
        };
        if self.done >= quest.max_resets {
            return;
        }
        let upgrade = match &quest.upgrade_if {
            Some(u) => u.get_as_int(w) != 0,
            None => false,
        };
        let interval = self.pick(quest, &quest.intervals_ms);
        if upgrade {
            let amount = self.pick(quest, &quest.upgrade_amounts_ms);
            self.progress = if amount < 0 { interval } else { self.progress + amount };
        } else {
            self.progress += quest.hit_speed.apply_as_int(w, STEP_MS);
        }
        if self.progress >= interval {
            if let Some(reached) = quest.on_interval_reached {
                action_holder::schedule_caused(
                    w,
                    holder,
                    me.sibling(reached),
                    OWN_DELAY,
                    false,
                    Some(holder),
                );
            }
            self.done += 1;
            if self.done < quest.max_resets {
                self.progress -= interval;
            }
        }
    }

    pub fn pick(&self, quest: &TimerQuest, values: &[i32]) -> i32 {
        if values.len() == 1 {
            values[0]
        } else {
            values[self.done.min(quest.max_resets - 1) as usize]
        }
    }
}

impl CountingRun for TimerQuestRun {
    fn counter(&self) -> i64 {
        TimerQuestRun::counter(self)
    }
}
