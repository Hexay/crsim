//! An attack chain run's phase buff removal, the reach test, the active targeting,
//! the reference setter and the row schedule.

use super::{AttackChainRun, columns};
use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::buff_component as buffs;
use crate::battle::unit::character_entity::{self, TARGETING_SLOT};
use crate::battle::unit::world_entity;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::target::attack_range;
use crate::pathfinding::target::range_test;

impl AttackChainRun {
    pub(super) fn remove_buff(&mut self, w: &mut BattleWorld) {
        let tree = w.tree(self.chain.tree);
        if self.buff_on
            && let Some(buff) = &columns(&tree, self.chain).chain_phase_buff
        {
            buffs::remove_row(w, self.unit, buff);
            self.buff_on = false;
        }
    }

    pub(super) fn reaches(&self, w: &BattleWorld, object: Option<EntityRef>) -> bool {
        let Some(object) = object else {
            return false;
        };
        let c = w.ch(self.unit);
        let t = &c.entity.targeting;
        range_test::range_test(
            object,
            c.entity.view.x,
            c.entity.view.y,
            attack_range::attack_range(t, w),
            attack_range::min_range(t),
            false,
            w,
        )
    }

    pub(super) fn active_targeting(&self, w: &BattleWorld) -> bool {
        w.ch(self.unit).entity.base.is_active(TARGETING_SLOT)
    }

    pub(super) fn set_reference(&mut self, w: &mut BattleWorld, reference: Option<EntityRef>, refresh: bool) {
        character_entity::selection_set_reference(w, self.unit, reference, refresh, false, false);
    }

    pub(super) fn schedule(&mut self, w: &mut BattleWorld, row: Option<&str>) {
        let Some(row) = row else {
            return;
        };
        let built = world_entity::build_action(w, self.unit, row);
        action_holder::schedule_caused(w, self.holder, built, OWN_DELAY, false, Some(self.holder));
    }
}
