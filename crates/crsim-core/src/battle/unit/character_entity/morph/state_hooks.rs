//! postHook's `EntityStateVisit.stateVisit` over the unit's timers and movement held out of the
//! slot: the StateQueries hooks (buildStateQueries) and the setter put them back for each call,
//! so battle code sees one object.

use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::r#move::movement_state::MovementState;
use crate::pathfinding::state::entity_state_visit;
use crate::pathfinding::state::resume_helper::StateCalls;
use crate::pathfinding::state::state_queries::StateHooks;
use crate::pathfinding::state::state_setter::StateSetter;
use crate::pathfinding::state::state_timers::StateTimers;
use crate::pathfinding::state::state_visit_globals::StateVisitGlobals;

use super::super::movement_chain::touchdown_goal_row;
use super::super::{
    ability_fired, ability_gate, cast_orientation, not_attacking_section, set_state, set_state_holding, swap_with_slot,
    unit_ref,
};
use super::{StateHooksHost, deploy_end_visit, hide_visit, kamikaze_drain, landing_end};

/// Runs `f` with the visit's held components back in the unit's slot.
fn in_slot<R>(
    w: &mut BattleWorld,
    me: EntityRef,
    timers: &mut StateTimers,
    mut movement: Option<&mut MovementState>,
    f: impl FnOnce(&mut BattleWorld, EntityRef) -> R,
) -> R {
    swap_with_slot(w, me, movement.as_deref_mut(), None, Some(&mut *timers));
    let r = f(w, me);
    swap_with_slot(w, me, movement, None, Some(timers));
    r
}

impl StateHooks<BattleWorld> for StateHooksHost {
    fn ability_trigger_ready(
        &mut self,
        w: &mut BattleWorld,
        _entity: EntityRef,
        timers: &mut StateTimers,
        movement: Option<&mut MovementState>,
    ) -> bool {
        in_slot(w, self.me, timers, movement, ability_gate)
    }

    // The two hooks every visit calls skip the swaps when their row makes them return at once.
    fn not_attacking(&mut self, w: &mut BattleWorld, _: EntityRef, t: &mut StateTimers, m: Option<&mut MovementState>) {
        if w.ch(self.me).entity.data.buff_when_not_attacking.is_some() {
            in_slot(w, self.me, t, m, not_attacking_section)
        }
    }

    fn kamikaze_drain(&mut self, w: &mut BattleWorld, _: EntityRef, t: &mut StateTimers, m: Option<&mut MovementState>) {
        let c = w.ch(self.me);
        if c.entity.data.kamikaze_time_ms >= 1 && c.kamikaze_hit_ended {
            in_slot(w, self.me, t, m, kamikaze_drain)
        }
    }

    fn deploy_end_visit(&mut self, w: &mut BattleWorld, _: EntityRef, t: &mut StateTimers, m: Option<&mut MovementState>) {
        in_slot(w, self.me, t, m, deploy_end_visit)
    }

    fn hide(&mut self, w: &mut BattleWorld, _: EntityRef, t: &mut StateTimers, m: Option<&mut MovementState>) {
        in_slot(w, self.me, t, m, hide_visit)
    }

    fn ability_effect(&mut self, w: &mut BattleWorld, _: EntityRef, t: &mut StateTimers, m: Option<&mut MovementState>) {
        in_slot(w, self.me, t, m, ability_fired)
    }

    fn landing_end(&mut self, w: &mut BattleWorld, _: EntityRef, t: &mut StateTimers, m: Option<&mut MovementState>) {
        in_slot(w, self.me, t, m, landing_end)
    }

    fn cast_orientation(&mut self, w: &mut BattleWorld, _: EntityRef, t: &mut StateTimers, m: Option<&mut MovementState>) {
        in_slot(w, self.me, t, m, cast_orientation)
    }
}

/// The unit's `setter` as the state visit's StateSetter.
struct VisitSetter {
    me: EntityRef,
}

impl StateSetter<BattleWorld> for VisitSetter {
    fn set_state(&mut self, w: &mut BattleWorld, _entity: EntityRef, new_state: i32) {
        set_state(w, self.me, new_state);
    }

    fn set_state_held(
        &mut self,
        w: &mut BattleWorld,
        _entity: EntityRef,
        new_state: i32,
        timers: &mut StateTimers,
        movement: Option<&mut MovementState>,
    ) {
        set_state_holding(w, self.me, movement, None, Some(timers), new_state);
    }
}

/// `EntityStateVisit.stateVisit(view, timers, movement, stateConfig, globals, stateQueries(),
/// calls, setter)` from postHook.
pub fn state_visit(w: &mut BattleWorld, me: EntityRef, calls: &mut StateCalls) {
    let mut timers = StateTimers::default();
    let mut movement = MovementState::new();
    swap_with_slot(w, me, Some(&mut movement), None, Some(&mut timers));
    let config = unit_ref(w, me).state_config.clone();
    let mut queries = w.ch_mut(me).state_queries();
    // libg LogicCharacter_setScored 0x12ab618 (+0x198, never cleared): the visit (0x12a5bc8) stands it on the goal row.
    timers.stops_at_goal_row |= w.touchdown_scorer() == Some(me);
    if timers.stops_at_goal_row {
        queries.goal_row = touchdown_goal_row(w, me).expect("a scorer under Touchdown");
    }
    entity_state_visit::state_visit(
        w,
        me,
        &mut timers,
        Some(&mut movement),
        &config,
        &StateVisitGlobals::standard(),
        &queries,
        &mut StateHooksHost { me },
        calls,
        &mut VisitSetter { me },
    );
    swap_with_slot(w, me, Some(&mut movement), None, Some(&mut timers));
}
