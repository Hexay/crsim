//! The hooks the constructor installs on the unit's `GridStateSetter`, as the `SetterHost` (HookStates' methods are in group.rs).

use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_entity as ce;
use crate::battle::unit::world_entity;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_state_setter::{GridStateSetter, GridStateSetterHost};
use crate::pathfinding::r#move::movement_state::MovementState;
use crate::pathfinding::state::state_timers::StateTimers;
use crate::pathfinding::target::targeting_state::TargetingState;

use ce::TARGETING_SLOT;

/// The unit's setter host: the hooks the constructor installs on the
/// `GridStateSetter`, plus `HookStates` (group.rs). The components are
/// the ones taken out of the entity for the call (see `with_setter`).
pub struct SetterHost<'a> {
    pub me: EntityRef,
    pub movement: Option<&'a mut MovementState>,
    pub targeting: Option<&'a mut TargetingState>,
    pub timers: &'a mut StateTimers,
}

impl SetterHost<'_> {
    /// Runs `f` with the host's components back in the unit's slot, so battle code reaching the
    /// unit through the world sees them (one shared state); takes them out again after.
    pub fn around<R>(&mut self, w: &mut BattleWorld, f: impl FnOnce(&mut BattleWorld) -> R) -> R {
        self.swap(w);
        let r = f(w);
        self.swap(w);
        r
    }

    fn swap(&mut self, w: &mut BattleWorld) {
        ce::swap_with_slot(
            w,
            self.me,
            self.movement.as_deref_mut(),
            self.targeting.as_deref_mut(),
            Some(&mut *self.timers),
        );
    }

    /// `combatGate(isActive(TARGETING_SLOT), setter::prepareRoute)` (:735, :740).
    fn combat_gate(&mut self, w: &mut BattleWorld) {
        let me = self.me;
        self.around(w, |w| {
            let on = w.ch(me).entity.base.is_active(TARGETING_SLOT);
            world_entity::combat_gate(w, me, on, |w| ce::prepare_route(w, me));
        });
    }
}

impl GridStateSetterHost<BattleWorld> for SetterHost<'_> {
    fn movement(&mut self) -> Option<&mut MovementState> {
        self.movement.as_deref_mut()
    }

    fn targeting(&mut self) -> Option<&mut TargetingState> {
        self.targeting.as_deref_mut()
    }

    fn casting_timers(&mut self) -> &mut StateTimers {
        self.timers
    }

    fn prepare_route(&mut self, w: &mut BattleWorld) {
        let me = self.me;
        let Some(movement) = self.movement.as_deref_mut() else { return };
        // The chain reads the targeting and timers from the slot; the movement stays held.
        ce::swap_with_slot(w, me, None, self.targeting.as_deref_mut(), Some(&mut *self.timers));
        ce::with_movement_chain(w, me, movement, |w, m, queries, chain| {
            chain.prepare_route(m, w, me, queries);
        });
        ce::swap_with_slot(w, me, None, self.targeting.as_deref_mut(), Some(&mut *self.timers));
    }

    fn targeting_switched_on(&mut self, w: &BattleWorld) -> bool {
        w.ch(self.me).entity.base.is_active(TARGETING_SLOT)
    }

    fn charge_range_from_modifiers(&mut self, w: &BattleWorld) -> i32 {
        w.ch(self.me).entity.buffs.override_charge_range()
    }

    /// Only for such a row.
    fn deploying_entry(&mut self, w: &mut BattleWorld) {
        let data = &w.ch(self.me).entity.data;
        if !(data.spawn_attach || data.pushes_on_deploy()) {
            return;
        }
        let me = self.me;
        self.around(w, |w| ce::entered_deploying(w, me));
    }

    fn attacking_exit(&mut self, w: &mut BattleWorld) {
        let c = w.ch_mut(self.me);
        if c.entity.data.buff_when_not_attacking.is_some() {
            c.not_attacking_timer_ms = c.entity.data.buff_when_not_attacking_time_ms;
        }
    }

    fn pathfind_entry(&mut self, w: &mut BattleWorld) {
        let me = self.me;
        self.around(w, |w| w.pathfind_entered(me));
    }

    fn ingame_pathfind_exit_gate(&mut self, w: &mut BattleWorld, _setter: &GridStateSetter) {
        self.combat_gate(w);
    }

    fn tail_gate(&mut self, w: &mut BattleWorld, _setter: &GridStateSetter) {
        self.combat_gate(w);
    }

    fn casting_combat_gate(&mut self, w: &mut BattleWorld, _setter: &GridStateSetter) {
        let me = self.me;
        self.around(w, |w| ce::state_tail_gate(w, me));
    }

    fn casting_effect(&mut self, w: &mut BattleWorld, _setter: &GridStateSetter) {
        let me = self.me;
        self.around(w, |w| ce::ability_fired(w, me));
    }

    fn casting_orientation(&mut self, w: &mut BattleWorld) {
        let me = self.me;
        self.around(w, |w| ce::cast_orientation(w, me));
    }

    fn following_components(&mut self, w: &mut BattleWorld, on: bool) {
        SetterHost::following_components(self, w, on);
    }

    fn following_movement_on(&mut self, w: &mut BattleWorld) {
        SetterHost::following_movement_on(self, w);
    }

    fn following_targeting_on(&mut self, w: &BattleWorld) -> bool {
        SetterHost::following_targeting_on(self, w)
    }

    fn following_drop_reference_out_of_range(&mut self, w: &mut BattleWorld) {
        SetterHost::following_drop_reference_out_of_range(self, w);
    }

    fn following_stand_or_relocate(&mut self, w: &mut BattleWorld) {
        SetterHost::following_stand_or_relocate(self, w);
    }

    fn following_tail_gate(&mut self, w: &mut BattleWorld, _setter: &GridStateSetter) {
        SetterHost::following_tail_gate(self, w);
    }

    fn dash_exit_chain(&mut self, w: &mut BattleWorld, new_state: i32) -> bool {
        let me = self.me;
        self.around(w, |w| ce::chain_dash(w, me, new_state))
    }

    fn dash_exit_end(&mut self, w: &mut BattleWorld) {
        let me = self.me;
        self.around(w, |w| ce::dash_reset(w, me));
    }

    fn dash_exited(&mut self, w: &mut BattleWorld) {
        let me = self.me;
        self.around(w, |w| crate::battle::unit::world_entity::run_after_dash_action(w, me));
    }

    fn dash_entered(&mut self, w: &mut BattleWorld) {
        let me = self.me;
        self.around(w, |w| crate::battle::unit::world_entity::run_starting_dash_action(w, me));
    }
}
