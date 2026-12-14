//! The runs' refusals (refuseRun, refuseCloneOrRider,
//! refuseRider, the chains'), instigator() and the build-failure throw.

use crate::battle::action::action_ref::ActionRef;
use crate::battle::data::failure::Failure;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

pub(super) fn action_name(w: &BattleWorld, action: ActionRef) -> String {
    w.tree(action.tree).get(action.id).name().to_owned()
}

/// The attack chains' refusal (CharacterEntity:2833, :2848).
pub(super) fn refuse_chain(w: &BattleWorld, me: EntityRef, action: ActionRef) {
    let c = w.ch(me);
    if c.clone || c.parent.is_some() || !c.riders.is_empty() {
        crate::refuse!(
            "{} on {}, a clone, a rider or a carrier, not modelled",
            action_name(w, action),
            c.entity.name()
        );
    }
}

/// A build failure thrown inside the step: a refusal as the typed payload, the rest as panics.
pub(super) fn throw(failure: Failure) -> ! {
    match failure {
        Failure::Unsupported(refusal) => std::panic::panic_any(refusal),
        other => panic!("{other}"),
    }
}

/// The three run refusals (CharacterEntity:2991-3019): `what` is the refused kind of unit.
fn refuse_if(w: &BattleWorld, me: EntityRef, action: &str, refused: bool, what: &str) {
    if refused {
        crate::refuse!("{action} runs on {}, {what}, not modelled", w.ch(me).entity.name());
    }
}

pub(super) fn refuse_run(w: &BattleWorld, me: EntityRef, action: &str) {
    let c = w.ch(me);
    let refused = c.clone || c.parent.is_some() || !c.riders.is_empty();
    refuse_if(w, me, action, refused, "a clone, a rider or a carrier");
}

pub(super) fn refuse_clone_or_rider(w: &BattleWorld, me: EntityRef, action: &str) {
    let c = w.ch(me);
    refuse_if(w, me, action, c.clone || c.parent.is_some(), "a clone or a rider");
}

pub(super) fn refuse_rider(w: &BattleWorld, me: EntityRef, action: &str) {
    refuse_if(w, me, action, w.ch(me).parent.is_some(), "a rider");
}

pub(super) fn instigator(w: &BattleWorld, instigator: Option<EntityRef>) -> Option<EntityRef> {
    instigator.filter(|&e| w.as_we(e).is_some())
}
