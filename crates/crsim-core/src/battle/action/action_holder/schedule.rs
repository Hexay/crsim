//! ActionHolder:236-455: schedule, start, the cause's point, the active context and the in-pass
//! test. The thread-local `ACTIVE` is `w.active_context`; `current` is the holder's field.
//! Gotcha: nothing restores `current`/`ACTIVE` on unwind; a refusal unwinding through a
//! start leaves them set, which only a catch-and-continue site above could observe.

use super::{Entry, OWN_DELAY, TICK_MS, holder, holder_mut, listener, owner};
use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_instance::{self as instance, ActionInstance};
use crate::battle::action::action_owner;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::battle_action::{self, defaults};
use crate::battle::action::functions::IntSupplier;
use crate::battle::battle_entity::BattleEntities;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

pub fn schedule(w: &mut BattleWorld, holder: EntityRef, action: ActionRef, delay_ms: i32) {
    schedule_immediate(w, holder, action, delay_ms, false);
}

pub fn schedule_immediate(
    w: &mut BattleWorld,
    holder: EntityRef,
    action: ActionRef,
    delay_ms: i32,
    immediate: bool,
) {
    schedule_caused(w, holder, action, delay_ms, immediate, None);
}

pub fn schedule_caused(
    w: &mut BattleWorld,
    holder: EntityRef,
    action: ActionRef,
    delay_ms: i32,
    immediate: bool,
    instigator: Option<EntityRef>,
) {
    schedule_with_context(w, holder, action, delay_ms, immediate, instigator, None);
}

pub fn schedule_with_context(
    w: &mut BattleWorld,
    holder: EntityRef,
    action: ActionRef,
    delay_ms: i32,
    immediate: bool,
    instigator: Option<EntityRef>,
    context: Option<ContextRef>,
) {
    let tree = w.tree(action.tree);
    let delay = if delay_ms == OWN_DELAY {
        defaults::delay_ms(&tree, action.id)
    } else {
        delay_ms
    };
    let cause_x = cause_x(w, instigator);
    crate::trace!(w, "ActionHolder_scheduleChain", w.base_id(holder), tree.get(action.id).name(), delay, immediate);
    if delay <= 0 && (immediate || in_pending_pass(w, holder)) {
        start_queued(w, holder, action, instigator, false, context, cause_x);
    } else {
        holder_mut(w, holder).pending.push(Entry {
            action,
            instigator,
            context,
            cause_x,
            ticks: delay.max(0) / TICK_MS,
        });
    }
    let before = holder_mut(w, holder).current;
    let active_before = w.active_context;
    holder_mut(w, holder).current = context;
    w.active_context = context;
    battle_action::scheduled(w, action, holder, delay, immediate, instigator, context);
    holder_mut(w, holder).current = before;
    w.active_context = active_before;
    if let Some(next) = defaults::next_action(&tree, action.id)
        && !defaults::next_action_wait(&tree, action.id)
    {
        let next = action.sibling(next);
        let next_delay = defaults::delay_ms(&tree, next.id);
        schedule_with_context(
            w,
            holder,
            next,
            (delay - defaults::delay_ms(&tree, action.id) + next_delay).max(0),
            immediate,
            instigator,
            context,
        );
    }
}

pub fn start(w: &mut BattleWorld, holder: EntityRef, action: ActionRef) {
    start_caused(w, holder, action, None);
}

pub fn start_caused(
    w: &mut BattleWorld,
    holder: EntityRef,
    action: ActionRef,
    instigator: Option<EntityRef>,
) {
    let cause_x = cause_x(w, instigator);
    start_queued(w, holder, action, instigator, false, None, cause_x);
}

pub fn cause_x(w: &BattleWorld, instigator: Option<EntityRef>) -> i32 {
    match instigator.and_then(|i| owner(w, i)) {
        None => 0,
        Some(o) => action_owner::action_x(w, o),
    }
}

/// The name of a listed instance's row, its serial and whether it has finished, in list order.
fn listed_names(w: &BattleWorld, h: EntityRef) -> Vec<(String, u32, bool)> {
    holder(w, h).map_or_else(Vec::new, |x| {
        x.running
            .iter()
            .map(|i| (w.tree(i.action.tree).get(i.action.id).name().to_owned(), i.serial, i.finished))
            .collect()
    })
}

pub(crate) fn start_queued(
    w: &mut BattleWorld,
    holder: EntityRef,
    action: ActionRef,
    instigator: Option<EntityRef>,
    queued: bool,
    context: Option<ContextRef>,
    cause_x: i32,
) {
    let tree = w.tree(action.tree);
    if defaults::singleton(&tree, action.id) {
        let name = tree.get(action.id).name().to_owned();
        for (listed, serial, finished) in listed_names(w, holder) {
            if listed == name {
                if !finished {
                    // Native-derived: a listed run of another cause doesn't stop the walk, so each
                    // cause gets its own run.
                    if !instance::same_run(w, holder, serial, instigator) {
                        continue;
                    }
                    let phase = holder_mut(w, holder).pass_phase;
                    listener::retriggering(w, holder, action, phase, queued);
                    instance::retrigger(w, holder, serial, instigator);
                    return;
                }
                break;
            }
        }
    }
    let h = holder_mut(w, holder);
    let before = h.current;
    let cause_x_before = h.starting_cause_x;
    h.current = context;
    h.starting_cause_x = cause_x;
    let active_before = w.active_context;
    w.active_context = context;
    started(w, holder, action, instigator, queued, context);
    let h = holder_mut(w, holder);
    h.current = before;
    h.starting_cause_x = cause_x_before;
    w.active_context = active_before;
}

/// The `try` body of `start` :389-406, past the singleton walk, with the context set.
fn started(
    w: &mut BattleWorld,
    holder: EntityRef,
    action: ActionRef,
    instigator: Option<EntityRef>,
    queued: bool,
    context: Option<ContextRef>,
) {
    let tree = w.tree(action.tree);
    if !holds(w, defaults::execute_if(&tree, action.id), true) {
        return;
    }
    crate::trace!(w, "ActionHolder_start", w.base_id(holder), tree.get(action.id).name(), instigator.map(|i| w.base_id(i)));
    let phase = holder_mut(w, holder).pass_phase;
    listener::starting(w, holder, action, phase, queued);
    let made = battle_action::start(w, action, holder, instigator, context);
    let phase = holder_mut(w, holder).pass_phase;
    listener::started(w, holder, action, phase);
    if let Some(mut made) = made {
        made.add_tags(defaults::tags(&tree, action.id));
        made.context = context;
        let serial = made.serial;
        // Listed before its own start: a run that start begins at once comes after it.
        holder_mut(w, holder).running.push(made);
        instance::start_listed(w, holder, serial);
    }
    if let Some(next) = defaults::next_action(&tree, action.id)
        && defaults::next_action_wait(&tree, action.id)
    {
        schedule_with_context(w, holder, action.sibling(next), OWN_DELAY, false, instigator, context);
    }
}

pub fn active_context(w: &BattleWorld) -> Option<ContextRef> {
    w.active_context
}

pub fn current_context(w: &BattleWorld, h: EntityRef) -> Option<ContextRef> {
    holder(w, h).and_then(|x| x.current)
}

pub fn starting_cause_x(w: &BattleWorld, h: EntityRef) -> i32 {
    holder(w, h).map_or(0, |x| x.starting_cause_x)
}

pub fn pass_phase(w: &BattleWorld, h: EntityRef) -> i32 {
    holder(w, h).map_or(0, |x| x.pass_phase)
}

pub fn in_pending_pass(w: &BattleWorld, holder: EntityRef) -> bool {
    let (battle, phase) = super::holder(w, holder).map_or((false, 0), |x| (x.battle_in_pending_pass, x.pass_phase));
    if battle {
        w.holder().is_in_pending_pass()
    } else {
        phase != 0
    }
}

pub fn holds(w: &mut BattleWorld, gate: Option<&IntSupplier>, absent: bool) -> bool {
    match gate {
        None => absent,
        Some(gate) => gate.get_as_int(w) != 0,
    }
}

/// Lists a run made elsewhere, reading its row's tags.
pub fn list(w: &mut BattleWorld, h: EntityRef, made: ActionInstance) {
    let tags = defaults::tags(&w.tree(made.action.tree), made.action.id);
    holder_mut(w, h).list(made, tags);
}
