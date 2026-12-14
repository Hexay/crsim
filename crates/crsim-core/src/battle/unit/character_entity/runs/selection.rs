//! The runs' calls into the unit's selection chain (AttackChainRun, DashingAttackChainRun,
//! TauntRun, WarpRun), outside any targeting visit.

use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::target::reference_setter;
use crate::pathfinding::target::selection_queries::SelectionQueries;

use super::super::with_selection_queries;

pub fn selection_validate(w: &mut BattleWorld, me: EntityRef, target: Option<EntityRef>, mode: i32) -> bool {
    with_selection_queries(w, me, |t, queries| queries.validate(t, target, mode))
}

pub fn set_reference_plain(w: &mut BattleWorld, me: EntityRef, reference: Option<EntityRef>) {
    selection_set_reference(w, me, reference, false, false, false);
}

pub fn selection_set_reference(
    w: &mut BattleWorld,
    me: EntityRef,
    reference: Option<EntityRef>,
    force_refresh: bool,
    suppress_wind_up_reload: bool,
    skip_recheck: bool,
) {
    with_selection_queries(w, me, |t, queries| {
        let mut outcome = std::mem::take(&mut queries.chain.outcome);
        reference_setter::set_reference(
            t,
            reference,
            force_refresh,
            suppress_wind_up_reload,
            skip_recheck,
            queries,
            &mut outcome,
        );
        queries.chain.outcome = outcome;
    });
}
