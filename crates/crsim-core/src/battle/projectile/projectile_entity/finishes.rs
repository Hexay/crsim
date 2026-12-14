//! A projectile's release and the flight's other finishes.

use super::{action_holder, build_own, release_pending};
use crate::battle::action::action_holder::{self as holders, OWN_DELAY};
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

pub fn release(w: &mut BattleWorld, me: EntityRef) {
    w.proj_mut(me).released = true;
    target_reached(w, me);
    release_pending(w, me);
}

pub fn finish_over_deflected(w: &mut BattleWorld, me: EntityRef) {
    release(w, me);
}

pub fn finish_rootless(w: &mut BattleWorld, me: EntityRef) {
    if w.proj(me).released {
        return;
    }
    w.proj_mut(me).released = true;
    release_pending(w, me);
}

pub fn finish_on_collision(w: &mut BattleWorld, me: EntityRef) {
    w.proj_mut(me).released = true;
    target_reached(w, me);
    release_pending(w, me);
}

pub fn target_reached(w: &mut BattleWorld, me: EntityRef) {
    let Some(row) = w.proj(me).data.on_target_reached_action.clone() else {
        return;
    };
    let reached = build_own(w, me, &row);
    let holder = action_holder(w, me);
    holders::schedule_caused(w, holder, reached, OWN_DELAY, false, Some(holder));
}
