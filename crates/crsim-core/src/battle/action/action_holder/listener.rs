//! `ActionHolder.Listener`'s calls, dispatched on the holder's `Listener`; the king's
//! ActivationListener bodies live in tower_entity. `Listener::Probe` is the tests' recorder.

use super::{Listener, holder};
use crate::battle::action::action_ref::ActionRef;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::tower_entity;
use crate::pathfinding::grid_entities::EntityRef;

#[cfg(test)]
use crate::battle::action::battle_action::probe;

fn listener(w: &BattleWorld, h: EntityRef) -> Listener {
    holder(w, h).map_or(Listener::None, |x| x.listener)
}

#[cfg(test)]
fn record(w: &BattleWorld, h: EntityRef, what: u8, action: ActionRef, line: impl Fn(&str) -> String) {
    if let Listener::Probe(mask) = listener(w, h) {
        probe::listened(w, mask, what, action, line);
    }
}

#[cfg_attr(not(test), allow(unused_variables))]
pub fn starting(w: &mut BattleWorld, h: EntityRef, action: ActionRef, _phase: i32, _queued: bool) {
    #[cfg(test)]
    record(w, h, probe::HEARD, action, |n| format!("starting {n}"));
}

#[cfg_attr(not(test), allow(unused_variables))]
pub fn retriggering(
    w: &mut BattleWorld,
    h: EntityRef,
    action: ActionRef,
    _phase: i32,
    _queued: bool,
) {
    #[cfg(test)]
    record(w, h, probe::HEARD, action, |n| format!("retriggering {n}"));
}

pub fn started(w: &mut BattleWorld, h: EntityRef, action: ActionRef, phase: i32) {
    if listener(w, h) == Listener::Activation {
        tower_entity::activation_started(w, h, action, phase);
    }
    #[cfg(test)]
    record(w, h, probe::STARTED, action, |n| format!("{n}@{phase}"));
}

pub fn finished(w: &mut BattleWorld, h: EntityRef, action: ActionRef) {
    if listener(w, h) == Listener::Activation {
        tower_entity::activation_finished(w, h, action);
    }
}

#[cfg_attr(not(test), allow(unused_variables))]
pub fn force_stopped(w: &mut BattleWorld, h: EntityRef, action: ActionRef) {
    #[cfg(test)]
    record(w, h, probe::RUNTIME, action, |n| format!("force stop {n}"));
}

pub fn removed(w: &mut BattleWorld, h: EntityRef, action: ActionRef) {
    if listener(w, h) == Listener::Activation {
        tower_entity::activation_removed(w, h, action);
    }
    #[cfg(test)]
    record(w, h, probe::RUNTIME, action, |n| format!("owner sees instance end {n}"));
}

#[cfg_attr(not(test), allow(unused_variables))]
pub fn dropped(w: &mut BattleWorld, h: EntityRef, action: ActionRef, ticks_left: i32) {
    #[cfg(test)]
    record(w, h, probe::DROPPED, action, |n| format!("{n} {ticks_left}"));
}
