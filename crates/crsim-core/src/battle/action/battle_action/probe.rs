//! Tests only: the recording row the action runtime tests build (a row, a leaf, the
//! holder tests' scheduler and push), its
//! run, a listener that records, and gates a test sets. Records go to a thread-local log.

use std::cell::RefCell;
use std::collections::BTreeSet;

use serde::Serialize;

use super::ActionId;
use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder;
use crate::battle::action::action_instance::{self, ActionInstance};
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::action_run::Run;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

thread_local! {
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static EVENTS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static CONTEXTS: RefCell<Vec<Option<ContextRef>>> = const { RefCell::new(Vec::new()) };
    static FINISHING: RefCell<BTreeSet<String>> = const { RefCell::new(BTreeSet::new()) };
    static FLAG: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Clears every record and every `finish_on_next_update`, so each test starts fresh.
pub fn reset() {
    take();
    take_events();
    take_contexts();
    FINISHING.with(|f| f.borrow_mut().clear());
    FLAG.with(|f| f.set(false));
}

/// Sets what `ProbeGate::Flag` answers (ActionHolderTest's `condition[0]`).
pub fn set_flag(on: bool) {
    FLAG.with(|f| f.set(on));
}

pub fn log(line: String) {
    LOG.with(|l| l.borrow_mut().push(line));
}

/// The runtime log since the last take, cleared.
pub fn take() -> Vec<String> {
    LOG.with(|l| std::mem::take(&mut *l.borrow_mut()))
}

/// The listener's records since the last take, cleared.
pub fn take_events() -> Vec<String> {
    EVENTS.with(|l| std::mem::take(&mut *l.borrow_mut()))
}

/// The context each recording start was handed, in start order, cleared.
pub fn take_contexts() -> Vec<Option<ContextRef>> {
    CONTEXTS.with(|l| std::mem::take(&mut *l.borrow_mut()))
}

/// `row.finishOnNextUpdate = true`: a run of that name finishes in its next step.
pub fn finish_on_next_update(name: &str) {
    FINISHING.with(|f| f.borrow_mut().insert(name.to_owned()));
}

/// What a probe listener records: `RUNTIME` the run pass's stops and removals into the log,
/// the others into the events.
pub const RUNTIME: u8 = 1;
pub const STARTED: u8 = 2;
pub const HEARD: u8 = 4;
pub const DROPPED: u8 = 8;

pub fn listened(w: &BattleWorld, mask: u8, what: u8, action: ActionRef, line: impl Fn(&str) -> String) {
    if mask & what == 0 {
        return;
    }
    let line = line(w.tree(action.tree).get(action.id).name());
    if what == RUNTIME {
        log(line);
    } else {
        EVENTS.with(|l| l.borrow_mut().push(line));
    }
}

/// A gate a test sets: `HasContext` answers 7 with the holder's current context and -7 without;
/// `Never` fails if it is evaluated; `ContextReads` answers 1 once the holder's current context
/// reads the key (ActionContextTest's interval stop gate); `Flag` answers `set_flag`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProbeGate {
    HasContext(EntityRef),
    Never,
    ContextReads(EntityRef, i32),
    Flag,
}

impl ProbeGate {
    pub fn get_as_int(self, w: &BattleWorld) -> i32 {
        match self {
            ProbeGate::HasContext(h) => {
                if action_holder::current_context(w, h).is_some() { 7 } else { -7 }
            }
            ProbeGate::Never => panic!("evaluated with no context"),
            ProbeGate::ContextReads(h, key) => match action_holder::current_context(w, h) {
                Some(c) if w.context(c).read(key).is_some() => 1,
                _ => 0,
            },
            ProbeGate::Flag => i32::from(FLAG.with(|f| f.get())),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Probe {
    pub row: ActionRow,
    /// Logs "scheduled"/"perform"/"new instance"/"update"/"retrigger" (ActionRuntimeTest's Row).
    pub logs: bool,
    pub lasting: bool,
    /// Schedules this action with no delay as it starts (ActionHolderTest's scheduler).
    pub schedules: Option<ActionId>,
    /// Records the holder's starting cause point (ActionHolderTest's push).
    pub cause_x: bool,
    /// Records the context it starts with (ActionContextTest's Leaf).
    pub records_context: bool,
}

impl Probe {
    pub fn new(row: ActionRow) -> Self {
        Probe {
            row,
            logs: false,
            lasting: false,
            schedules: None,
            cause_x: false,
            records_context: false,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn scheduled(
        &self,
        _w: &mut BattleWorld,
        _me: ActionRef,
        _holder: EntityRef,
        _delay_ms: i32,
        _immediate: bool,
        _instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) {
        if self.logs {
            log(format!("scheduled {}", self.row.name));
        }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        holder: EntityRef,
        _instigator: Option<EntityRef>,
        context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        if self.records_context {
            log(self.row.name.clone());
            CONTEXTS.with(|c| c.borrow_mut().push(context));
        }
        if self.cause_x {
            log(action_holder::starting_cause_x(w, holder).to_string());
        }
        if let Some(next) = self.schedules {
            action_holder::schedule(w, holder, me.sibling(next), 0);
        }
        if self.logs {
            log(format!("perform {}", self.row.name));
        }
        if !self.lasting {
            return None;
        }
        if self.logs {
            log(format!("new instance {}", self.row.name));
        }
        let run = ProbeRun {
            name: self.row.name.clone(),
            logs: self.logs,
        };
        Some(ActionInstance::new(w, me, Run::Probe(Box::new(run))))
    }
}

#[derive(Clone, Debug, Default)]
pub struct ProbeRun {
    pub name: String,
    pub logs: bool,
}

impl ProbeRun {
    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        if self.logs {
            log(format!("update {}", self.name));
        }
        if FINISHING.with(|f| f.borrow().contains(&self.name)) {
            action_instance::finish(w, holder, serial);
        }
    }

    pub fn retrigger(
        &mut self,
        _w: &mut BattleWorld,
        _holder: EntityRef,
        _serial: u32,
        _instigator: Option<EntityRef>,
    ) {
        if self.logs {
            log(format!("retrigger {}", self.name));
        }
    }
}
