//! Actions run as the owner reaches ages, and whether one may repeat.
//! Its run reads the owner's Age.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::action_instance::{self as instance, ActionInstance};
use crate::battle::action::action_owner;
use crate::battle::action::action_run::Run;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;
use crate::battle::action::battle_action::{Action, ActionId};

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "AliveTimer", rename_all = "camelCase")]
pub struct AliveTimer {
    pub row: ActionRow,
    pub ages_ms: Vec<i32>,
    pub actions: Vec<ActionId>,
    pub allow_repeat: bool,
}

impl AliveTimer {
    pub fn new(
        row: ActionRow,
        ages_ms: Vec<i32>,
        actions: Vec<ActionId>,
        allow_repeat: bool,
    ) -> Self {
        AliveTimer {
            row,
            ages_ms,
            actions,
            allow_repeat,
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
        let owner = action_holder::owner(w, holder).expect("an AliveTimer's holder has an owner");
        let age = action_owner::alive_age(w, owner);
        let run = Run::AliveTimerRun(Box::new(AliveTimerRun::new(age)));
        let mut made = ActionInstance::new(w, me, run);
        // Run's constructor finishes a mismatched row before it is listed.
        if self.ages_ms.is_empty() || self.actions.len() != self.ages_ms.len() {
            made.finish();
        }
        Some(made)
    }
}

pub fn age_ms(w: &BattleWorld, age: EntityRef) -> i32 {
    w.aoe(age).alive_age()
}

/// `AliveTimer.Run`; `age` is the owner (its Age).
#[derive(Clone, Debug, Default)]
pub struct AliveTimerRun {
    pub age: EntityRef,
    pub index: i32,
    pub count: i32,
}

impl AliveTimerRun {
    pub fn new(age: EntityRef) -> Self {
        AliveTimerRun {
            age,
            index: -1,
            count: -1,
        }
    }

    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let me = instance::action(w, holder, serial);
        let tree = w.tree(me.tree);
        let Action::AliveTimer(a) = tree.get(me.id) else {
            unreachable!("an AliveTimer run's action is an AliveTimer")
        };
        let previous = self.index;
        self.index = -1;
        let now = age_ms(w, self.age);
        let n = a.ages_ms.len() as i32;
        let mut found = -1;
        if n >= 1 && now >= a.ages_ms[0] {
            let mut i = 0;
            while i != n - 1 && now >= a.ages_ms[(i + 1) as usize] {
                i += 1;
            }
            self.index = i;
            found = i;
        }
        if found <= previous || !a.allow_repeat && found <= self.count {
            return;
        }
        self.count += 1;
        let fired = a.actions[found as usize];
        let owner = action_holder::owner(w, holder).expect("an AliveTimer's holder has an owner");
        action_owner::alive_timer_fired(w, owner, tree.get(fired).name());
        action_holder::schedule_caused(w, holder, me.sibling(fired), OWN_DELAY, false, Some(holder));
    }
}
