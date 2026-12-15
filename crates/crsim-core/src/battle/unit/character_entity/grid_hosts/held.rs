//! The held-component helpers every call into the unit's `GridStateSetter` goes through
//! (`setState`/`prepareRoute` act on the unit's one set of objects).

use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_entity::SetterHost;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_state_setter::GridStateSetter;
use crate::pathfinding::grid_unit_state::GridUnitState;
use crate::pathfinding::r#move::movement_state::MovementState;
use crate::pathfinding::state::state_timers::StateTimers;
use crate::pathfinding::target::targeting_config::TargetingConfig;
use crate::pathfinding::target::targeting_state::TargetingState;

/// The unit's grid state; panics for a character without one.
pub fn unit_ref(w: &BattleWorld, me: EntityRef) -> &GridUnitState {
    w.ch(me).unit.as_ref().expect("a character's grid unit state")
}

pub fn unit_mut(w: &mut BattleWorld, me: EntityRef) -> &mut GridUnitState {
    w.ch_mut(me).unit.as_mut().expect("a character's grid unit state")
}

fn placeholder_targeting() -> TargetingState {
    TargetingState::new(EntityRef(u32::MAX), TargetingConfig::default())
}

/// Swaps the given components with the unit's slot copies (movement: `unit.movement`, targeting:
/// `entity.targeting`, timers: `unit.timers`). Self-inverse: once to take out, once to put back.
pub fn swap_with_slot(
    w: &mut BattleWorld,
    me: EntityRef,
    movement: Option<&mut MovementState>,
    targeting: Option<&mut TargetingState>,
    timers: Option<&mut StateTimers>,
) {
    let c = w.ch_mut(me);
    if let Some(t) = targeting {
        std::mem::swap(t, &mut c.entity.targeting);
    }
    let unit = c.unit.as_mut().expect("a character's grid unit state");
    if let Some(m) = movement {
        std::mem::swap(m, &mut unit.movement);
    }
    if let Some(t) = timers {
        std::mem::swap(t, &mut unit.timers);
    }
}

/// Runs `f` with `movement` (held out of the slot by a visit) back in its slot.
pub fn with_movement_in_slot<R>(
    w: &mut BattleWorld,
    me: EntityRef,
    movement: &mut MovementState,
    f: impl FnOnce(&mut BattleWorld) -> R,
) -> R {
    swap_with_slot(w, me, Some(movement), None, None);
    let r = f(w);
    swap_with_slot(w, me, Some(movement), None, None);
    r
}

/// Builds the unit's `SetterHost` over the components a caller holds out of the slot (None: taken
/// from the slot here and put back after) and runs `f` with the setter.
pub fn with_setter<R>(
    w: &mut BattleWorld,
    me: EntityRef,
    movement: Option<&mut MovementState>,
    targeting: Option<&mut TargetingState>,
    f: impl FnOnce(&mut BattleWorld, &GridStateSetter, &mut SetterHost<'_>) -> R,
) -> R {
    with_setter_holding(w, me, movement, targeting, None, f)
}

/// `with_setter` that also takes the timers a visit holds out of the slot (None: taken from the slot).
pub fn with_setter_holding<R>(
    w: &mut BattleWorld,
    me: EntityRef,
    movement: Option<&mut MovementState>,
    targeting: Option<&mut TargetingState>,
    timers: Option<&mut StateTimers>,
    f: impl FnOnce(&mut BattleWorld, &GridStateSetter, &mut SetterHost<'_>) -> R,
) -> R {
    let setter = w.ch(me).setter.clone();
    let mut own_movement = MovementState::new();
    let mut own_targeting = placeholder_targeting();
    let mut own_timers = StateTimers::default();
    let take_movement = movement.is_none();
    let take_targeting = targeting.is_none();
    let take_timers = timers.is_none();
    swap_with_slot(
        w,
        me,
        take_movement.then_some(&mut own_movement),
        take_targeting.then_some(&mut own_targeting),
        take_timers.then_some(&mut own_timers),
    );
    let movement = match movement {
        Some(m) => m,
        None => &mut own_movement,
    };
    let targeting = match targeting {
        Some(t) => t,
        None => &mut own_targeting,
    };
    let timers = match timers {
        Some(t) => t,
        None => &mut own_timers,
    };
    let r = {
        let mut host = SetterHost { me, movement: Some(movement), targeting: Some(targeting), timers };
        f(w, &setter, &mut host)
    };
    swap_with_slot(
        w,
        me,
        take_movement.then_some(&mut own_movement),
        take_targeting.then_some(&mut own_targeting),
        take_timers.then_some(&mut own_timers),
    );
    r
}

/// `setState(view, state)` with the components a visit holds out of the slot.
pub fn set_state_held(
    w: &mut BattleWorld,
    me: EntityRef,
    movement: Option<&mut MovementState>,
    targeting: Option<&mut TargetingState>,
    state: i32,
) {
    set_state_holding(w, me, movement, targeting, None, state);
}

/// `set_state_held` that also hands in the timers the state visit holds out of the slot.
pub fn set_state_holding(
    w: &mut BattleWorld,
    me: EntityRef,
    movement: Option<&mut MovementState>,
    targeting: Option<&mut TargetingState>,
    timers: Option<&mut StateTimers>,
    state: i32,
) {
    // Changes only: the visit re-sets the same state every tick.
    if w.events.tracing() && w.we(me).view.state != state {
        crate::trace!(w, "Character_setState", w.base_id(me), w.we(me).view.state, state);
    }
    with_setter_holding(w, me, movement, targeting, timers, |w, setter, host| setter.set_state(w, host, me, state));
}

/// `setState(view, state)` outside any visit.
pub fn set_state(w: &mut BattleWorld, me: EntityRef, state: i32) {
    set_state_held(w, me, None, None, state);
}

/// `prepareRoute()` with the components a visit holds out of the slot.
pub fn prepare_route_held(
    w: &mut BattleWorld,
    me: EntityRef,
    movement: Option<&mut MovementState>,
    targeting: Option<&mut TargetingState>,
) {
    with_setter(w, me, movement, targeting, |w, setter, host| setter.prepare_route(w, host));
}

/// `prepareRoute()` outside any visit.
pub fn prepare_route(w: &mut BattleWorld, me: EntityRef) {
    prepare_route_held(w, me, None, None);
}
