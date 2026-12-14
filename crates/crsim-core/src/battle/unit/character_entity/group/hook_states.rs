//! HookStates (GridStateSetter.Following), as the setter
//! host's `following_*` methods.

use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_entity::{self as ce, MOVEMENT_SLOT, SetterHost, TARGETING_SLOT};
use crate::pathfinding::grid::cell_tests;
use crate::pathfinding::grid::relocation;
use crate::pathfinding::index::spatial_index::NEUTRAL_SIDE;
use crate::pathfinding::target::range_test;

/// `CharacterEntity.HookStates`, a `GridStateSetter.Following`: the setter
/// host's `following_*` methods.
impl SetterHost<'_> {
    pub fn following_components(&mut self, w: &mut BattleWorld, on: bool) {
        let me = self.me;
        self.around(w, |w| {
            ce::switch_component(w, me, MOVEMENT_SLOT, on);
            ce::switch_component(w, me, TARGETING_SLOT, on);
        });
    }

    pub fn following_movement_on(&mut self, w: &mut BattleWorld) {
        let me = self.me;
        self.around(w, |w| ce::switch_component(w, me, MOVEMENT_SLOT, true));
    }

    pub fn following_targeting_on(&mut self, w: &BattleWorld) -> bool {
        w.ch(self.me).entity.base.is_active(TARGETING_SLOT)
    }

    pub fn following_drop_reference_out_of_range(&mut self, w: &mut BattleWorld) {
        let t = self.targeting.as_deref_mut().expect("the unit's targeting state");
        if let Some(reference) = t.reference
            && !range_test::reference_in_range(t, reference, 0, &*w)
        {
            t.reference = None;
            t.kept_by_pending_damage_check = false;
        }
    }

    pub fn following_stand_or_relocate(&mut self, w: &mut BattleWorld) {
        let me = self.me;
        let (x, y) = {
            let view = &w.ch(me).entity.view;
            (view.x, view.y)
        };
        if cell_tests::cell_blocked(&w.grid, x, y) == 0 {
            return;
        }
        let mut reference = -1;
        if let Some(followed) = self.timers.follow_target
            && let Some(p) = w.as_proj(followed)
            && p.side != NEUTRAL_SIDE
            && let Some(owner) = p.owner
        {
            reference = w.we(owner).view.y;
        }
        let grid = &w.grid;
        let packed = relocation::relocate(grid.width, grid.height, x, y, reference, |col, row| {
            grid.water(col, row)
        });
        let (to_x, to_y) = (relocation::unpack_x(packed), relocation::unpack_y(packed));
        let id = w.base_id(me);
        w.events.relocated(w.tick, id, x, y, to_x, to_y);
        let view = &mut w.ch_mut(me).entity.view;
        view.x = to_x;
        view.y = to_y;
    }

    pub fn following_tail_gate(&mut self, w: &mut BattleWorld) {
        let me = self.me;
        self.around(w, |w| ce::state_tail_gate(w, me));
    }
}
