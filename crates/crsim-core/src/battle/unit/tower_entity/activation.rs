//! The king's activation condition and its ActivationListener,
//! which the holder's `Listener::Activation` dispatches to.

use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::battle_action::Action;
use crate::battle::expression::battle_functions;
use crate::battle::expression::expression_environment::ExpressionEnvironment;
use crate::battle::unit::activation_event::{ActivationEvent, ActivationKind};
use crate::battle::unit::battle_expression_environment::BattleExpressionEnvironment;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

pub fn condition_held(w: &mut BattleWorld, me: EntityRef) {
    let (damaged, tower_destroyed) = {
        let mut environment = BattleExpressionEnvironment { context: me, world: &mut *w };
        let damaged = environment.call(battle_functions::id("king_tower_damaged"), &[]) != 0;
        let tower_destroyed = environment.call(battle_functions::id("tower_destroyed"), &[]) != 0;
        (damaged, tower_destroyed)
    };
    let event = ActivationEvent { kind: ActivationKind::Condition, phase: 0, damaged, tower_destroyed };
    activation(w, me, &event);
}

fn activation(w: &mut BattleWorld, me: EntityRef, event: &ActivationEvent) {
    let tick = w.tick();
    let id = w.base_id(me);
    w.events.activation(tick, id, event);
}

fn is_kind(w: &BattleWorld, action: ActionRef, test: fn(&Action) -> bool) -> bool {
    test(w.tree(action.tree).get(action.id))
}

pub fn activation_started(w: &mut BattleWorld, me: EntityRef, action: ActionRef, phase: i32) {
    if is_kind(w, action, |a| matches!(a, Action::WithDuration(_))) {
        activation(w, me, &ActivationEvent::of(ActivationKind::ActivatingStarted, phase));
    } else if is_kind(w, action, |a| matches!(a, Action::Filter(_))) {
        activation(w, me, &ActivationEvent::of(ActivationKind::Effect, phase));
    }
}

/// `action` is the
/// instance's action, all the listener reads.
pub fn activation_finished(w: &mut BattleWorld, me: EntityRef, action: ActionRef) {
    if is_kind(w, action, |a| matches!(a, Action::WaitToActivate(_))) {
        condition_held(w, me);
    } else if is_kind(w, action, |a| matches!(a, Action::WithDuration(_))) {
        activation(w, me, &ActivationEvent::of(ActivationKind::ActivatingFinished, 0));
    }
}

pub fn activation_removed(w: &mut BattleWorld, me: EntityRef, action: ActionRef) {
    if is_kind(w, action, |a| matches!(a, Action::WithDuration(_))) {
        activation(w, me, &ActivationEvent::of(ActivationKind::ActivatingRemoved, 0));
    }
}
