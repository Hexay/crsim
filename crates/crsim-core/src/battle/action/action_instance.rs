//! One run of an action that lasts: the state every run shares, and its
//! kind-specific state as `run` (`action_run::Run`). The holder lists instances; a run's own code reaches its
//! instance by `serial` through the helpers here, never by index (the list changes under a step).
//! Split: action_instance/hooks.rs dispatches the overridable hooks over `Run`.

mod hooks;

pub use hooks::*;

use super::action_context::ContextRef;
use super::action_holder::holder_mut;
use super::action_ref::ActionRef;
use super::action_run::Run;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Default)]
pub struct ActionInstance {
    /// The run's identity, from `w.next_serial()`.
    pub serial: u32,
    pub action: ActionRef,
    pub tags: i64,
    pub finished: bool,
    pub context: Option<ContextRef>,
    pub run: Run,
}

impl ActionInstance {
    pub fn new(w: &mut BattleWorld, action: ActionRef, run: Run) -> Self {
        ActionInstance {
            serial: w.next_serial(),
            action,
            tags: 0,
            finished: false,
            context: None,
            run,
        }
    }

    pub fn finish(&mut self) {
        self.finished = true;
    }

    pub fn add_tags(&mut self, more: i64) {
        self.tags |= more;
    }

    pub fn clear_tags(&mut self, mask: i64) {
        self.tags &= !mask;
    }
}

/// The listed instance of `serial` on `holder`'s holder; panics if it is not listed.
pub fn listed(w: &mut BattleWorld, holder: EntityRef, serial: u32) -> &mut ActionInstance {
    holder_mut(w, holder)
        .instance_mut(serial)
        .unwrap_or_else(|| panic!("run {serial} is not listed"))
}

/// The instance's base finish, which runs with their own finish call (hooks::finish dispatches
/// to them).
pub fn finish_base(w: &mut BattleWorld, holder: EntityRef, serial: u32) {
    listed(w, holder, serial).finish();
}

/// `ActionInstance::add_tags` from a run's own code.
pub fn add_tags(w: &mut BattleWorld, holder: EntityRef, serial: u32, more: i64) {
    listed(w, holder, serial).add_tags(more);
}

/// `ActionInstance::clear_tags` from a run's own code.
pub fn clear_tags(w: &mut BattleWorld, holder: EntityRef, serial: u32, mask: i64) {
    listed(w, holder, serial).clear_tags(mask);
}

pub fn context(w: &mut BattleWorld, holder: EntityRef, serial: u32) -> Option<ContextRef> {
    listed(w, holder, serial).context
}

/// The instance's action, from a run's own code.
pub fn action(w: &mut BattleWorld, holder: EntityRef, serial: u32) -> ActionRef {
    listed(w, holder, serial).action
}

/// Takes the run out of its listed instance for a hook (Run::None stays behind); None if the
/// instance is no longer listed.
pub fn take_run(w: &mut BattleWorld, holder: EntityRef, serial: u32) -> Option<Run> {
    holder_mut(w, holder)
        .instance_mut(serial)
        .map(|i| std::mem::take(&mut i.run))
}

/// Puts a run back after its hook; dropped if the hook's own code removed the instance.
pub fn put_run(w: &mut BattleWorld, holder: EntityRef, serial: u32, run: Run) {
    if let Some(i) = holder_mut(w, holder).instance_mut(serial) {
        i.run = run;
    }
}
