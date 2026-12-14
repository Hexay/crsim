//! ActionHolder:485-550 and 661-685: the pending pass, the run pass, the instigator drop and the
//! end-of-tick countdown (the `EntityActions` passes, which the world answers by handle).

use super::{holder_mut, holds, listener, remove_by_swap, start_queued};
use crate::battle::action::action_instance as instance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::battle_action::{ANY_PHASE, defaults};
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

pub fn pending_pass(w: &mut BattleWorld, holder: EntityRef, phase: i32) {
    holder_mut(w, holder).pass_phase = phase;
    let mut i = 0;
    while i < holder_mut(w, holder).pending.len() {
        let entry = holder_mut(w, holder).pending[i].clone();
        let tree = w.tree(entry.action.tree);
        let wanted = defaults::phase(&tree, entry.action.id);
        if entry.ticks <= 0
            && (wanted == ANY_PHASE || wanted == phase)
            && !holds(w, defaults::paused_if(&tree, entry.action.id), false)
        {
            remove_by_swap(&mut holder_mut(w, holder).pending, i);
            start_queued(
                w,
                holder,
                entry.action,
                entry.instigator,
                true,
                entry.context,
                entry.cause_x,
            );
        } else {
            i += 1;
        }
    }
    holder_mut(w, holder).pass_phase = 0;
}

/// Moves the pending entries from `mark` on ahead of the last due entry of `ahead_of`, if one is pending.
pub fn queue_ahead_of(w: &mut BattleWorld, holder: EntityRef, mark: usize, ahead_of: ActionRef) {
    let pending = &mut holder_mut(w, holder).pending;
    if let Some(at) = pending[..mark].iter().rposition(|e| e.action == ahead_of && e.ticks <= 0) {
        let moved = pending.len() - mark;
        pending[at..].rotate_right(moved);
    }
}

pub fn run_pass(w: &mut BattleWorld, holder: EntityRef, tick: i32) {
    holder_mut(w, holder).last_tick = tick;
    let mut i = 0;
    while i < holder_mut(w, holder).running.len() {
        let (serial, action, finished, context) = {
            let x = &holder_mut(w, holder).running[i];
            (x.serial, x.action, x.finished, x.context)
        };
        if finished {
            remove_by_swap(&mut holder_mut(w, holder).running, i);
            listener::removed(w, holder, action);
            continue;
        }
        let before = holder_mut(w, holder).current;
        let active_before = w.active_context;
        holder_mut(w, holder).current = context;
        w.active_context = context;
        let tree = w.tree(action.tree);
        let stopped = holds(w, defaults::force_stop_if(&tree, action.id), false);
        if !stopped {
            instance::update(w, holder, serial);
        }
        holder_mut(w, holder).current = before;
        w.active_context = active_before;
        if stopped {
            instance::finish(w, holder, serial);
            listener::force_stopped(w, holder, action);
            remove_by_swap(&mut holder_mut(w, holder).running, i);
            listener::removed(w, holder, action);
            continue;
        }
        if holder_mut(w, holder).instance(serial).is_some_and(|x| x.finished) {
            listener::finished(w, holder, action);
        }
        i += 1;
    }
}

pub fn instigator_left(w: &mut BattleWorld, holder: EntityRef, left: EntityRef) {
    // 17.456: a morph's replacement becomes the source, nothing dropped (0x12ae280, 0x129d77c).
    let replacement = if w.records.as_ref().is_some_and(|r| crate::battle::data::client_17_456::plays(r.tables().version())) {
        w.as_ch(left).and_then(|c| c.morphed_into)
    } else {
        None
    };
    let mut i = 0;
    while i < holder_mut(w, holder).pending.len() {
        let (action, instigator, ticks) = {
            let e = &holder_mut(w, holder).pending[i];
            (e.action, e.instigator, e.ticks)
        };
        if instigator == Some(left) && replacement.is_some() {
            holder_mut(w, holder).pending[i].instigator = replacement;
            i += 1;
        } else if instigator == Some(left)
            && defaults::abort_if_instigator_dies(&w.tree(action.tree), action.id)
        {
            listener::dropped(w, holder, action, ticks);
            remove_by_swap(&mut holder_mut(w, holder).pending, i);
        } else {
            i += 1;
        }
    }
}

/// The row names of the holder's pending actions still counting down.
pub fn pending_names(w: &mut BattleWorld, holder: EntityRef) -> Vec<String> {
    let pending = holder_mut(w, holder).pending.clone();
    pending
        .iter()
        .filter(|e| e.ticks > 0)
        .map(|e| w.tree(e.action.tree).get(e.action.id).name().to_owned())
        .collect()
}

pub fn end_of_tick(w: &mut BattleWorld, holder: EntityRef) {
    // No floor: a held entry keeps counting down past zero.
    for entry in &mut holder_mut(w, holder).pending {
        entry.ticks -= 1;
    }
}
