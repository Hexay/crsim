//! One entity's scheduled actions: the queue of pending entries and the list of running instances.
//! The holder is a field of its owner; a holder is named by the owner's `EntityRef`,
//! and its methods are free fns over `w` and that handle.
//! Split: action_holder/access.rs finds an owner's holder, action_holder/schedule.rs holds
//! schedule and start, action_holder/passes.rs the passes,
//! action_holder/notices.rs the notices to the running instances,
//! action_holder/listener.rs the Listener's dispatch.

mod access;
mod listener;
mod notices;
mod passes;
mod schedule;

pub use access::*;
pub use listener::*;
pub use notices::*;
pub use passes::*;
pub use schedule::*;

use super::action_context::ContextRef;
use super::action_instance::ActionInstance;
use super::action_ref::ActionRef;
use crate::pathfinding::grid_entities::EntityRef;

pub const OWN_DELAY: i32 = -1;
pub(crate) const TICK_MS: i32 = 50;

/// `ActionHolder.Listener`: the one implementation is TowerEntity's ActivationListener (the king).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Listener {
    /// `new Listener() {}`: every default.
    #[default]
    None,
    /// `TowerEntity.ActivationListener`.
    Activation,
    /// Tests: a recorder of the calls the mask names (battle_action::probe).
    #[cfg(test)]
    Probe(u8),
}

/// `ActionHolder.Queued`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Queued {
    pub action: ActionRef,
    pub ticks: i32,
}

/// `ActionHolder.Entry`: a pending schedule.
#[derive(Clone, Debug, Default)]
pub struct Entry {
    pub action: ActionRef,
    pub instigator: Option<EntityRef>,
    pub context: Option<ContextRef>,
    pub cause_x: i32,
    pub ticks: i32,
}

#[derive(Clone, Debug)]
pub struct ActionHolder {
    pub pending: Vec<Entry>,
    pub running: Vec<ActionInstance>,
    pub pass_phase: i32,
    pub starting_cause_x: i32,
    pub current: Option<ContextRef>,
    pub last_tick: i32,
    pub owner: Option<EntityRef>,
    /// Whether the battle's holder is in its pending pass; false for none.
    pub battle_in_pending_pass: bool,
    pub listener: Listener,
}

impl Default for ActionHolder {
    fn default() -> Self {
        ActionHolder::new(None, false)
    }
}

impl ActionHolder {
    pub fn new(owner: Option<EntityRef>, battle_in_pending_pass: bool) -> Self {
        ActionHolder {
            pending: Vec::new(),
            running: Vec::new(),
            pass_phase: 0,
            starting_cause_x: 0,
            current: None,
            last_tick: -1,
            owner,
            battle_in_pending_pass,
            listener: Listener::None,
        }
    }

    pub fn tags(&self) -> i64 {
        self.running.iter().fold(0, |tags, instance| tags | instance.tags)
    }

    pub fn queued(&self) -> Vec<Queued> {
        self.pending
            .iter()
            .map(|e| Queued {
                action: e.action,
                ticks: e.ticks,
            })
            .collect()
    }

    pub fn queued_instigators(&self) -> Vec<Option<EntityRef>> {
        self.pending.iter().map(|e| e.instigator).collect()
    }

    pub fn list(&mut self, instance: ActionInstance, row_tags: i64) {
        let mut instance = instance;
        instance.add_tags(row_tags);
        self.running.push(instance);
    }

    /// The listed instance of a serial.
    pub fn instance(&self, serial: u32) -> Option<&ActionInstance> {
        self.running.iter().find(|i| i.serial == serial)
    }

    pub fn instance_mut(&mut self, serial: u32) -> Option<&mut ActionInstance> {
        self.running.iter_mut().find(|i| i.serial == serial)
    }
}

pub fn remove_by_swap<T>(list: &mut Vec<T>, index: usize) -> T {
    list.swap_remove(index)
}
