//! 17.456 hooks a unit runs on itself: OnTargetChangeAction (craft MEE) and OnAfterDashAction
//! (craft MED). Both queue on the unit's own holder with the unit as their cause.

use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

use super::{action_holder, entry_action_row};

/// Runs on every stored reference that is not a loss.
pub fn run_target_change_action(w: &mut BattleWorld, me: EntityRef, reference: Option<EntityRef>) {
    if reference.is_none() {
        return;
    }
    let name = w.we(me).data.on_target_change_action.clone();
    run_own(w, me, name);
}

pub fn run_after_dash_action(w: &mut BattleWorld, me: EntityRef) {
    let name = w.we(me).data.on_after_dash_action.clone();
    run_own(w, me, name);
}

/// libg Character_setState 0x12a4c58, state 3 entry: after the dashing flag, before the resets.
pub fn run_starting_dash_action(w: &mut BattleWorld, me: EntityRef) {
    let name = w.we(me).data.on_starting_dash_action.clone();
    run_own(w, me, name);
}

/// After a spawn pathfind's arrival and its morph (libg Character_stateVisit 0x12a5bc8).
pub fn run_deploy_pathfinding_stop_action(w: &mut BattleWorld, me: EntityRef) {
    let name = w.we(me).data.on_deploy_pathfinding_stop_action.clone();
    if name.is_some() && w.we(me).data.spawn_pathfind_morph.is_some() {
        crate::refuse!("{} morphs and runs an OnDeployPathfindingStopAction on arrival, not modelled", w.we(me).data.name);
    }
    run_own(w, me, name);
}

fn run_own(w: &mut BattleWorld, me: EntityRef, name: Option<String>) {
    let Some(name) = name else {
        return;
    };
    let row = entry_action_row(w, me, &name);
    let holder = action_holder(w, me);
    action_holder::schedule_caused(w, holder, row, OWN_DELAY, false, Some(holder));
}
