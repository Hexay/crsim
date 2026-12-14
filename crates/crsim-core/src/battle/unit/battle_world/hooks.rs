//! A hook's hold on its target and owner, follow, put down and drag.

use super::{BattleWorld, Slot};
use crate::battle::unit::character_entity::{self, TARGETING_SLOT};
use crate::battle::unit::world_entity;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state;

impl BattleWorld {
    pub fn hook_target_lost(&mut self, projectile: EntityRef) -> bool {
        match self.proj(projectile).target {
            None => true,
            Some(target) => !self.we(target).view.alive,
        }
    }

    pub fn hook_ended(&mut self, projectile: EntityRef) {
        let Some(owner) = self.proj(projectile).owner else {
            return;
        };
        if matches!(self.slot(owner), Slot::Character(_))
            && self.we(owner).view.state == grid_entity_state::COMPONENTS_DISABLED
        {
            character_entity::resume(self, owner);
        }
    }

    pub fn owner_lost(&mut self, projectile: EntityRef) -> bool {
        match self.proj(projectile).owner {
            None => true,
            Some(owner) => !self.we(owner).base.is_active(TARGETING_SLOT),
        }
    }

    pub fn hook_kept_off(&mut self, projectile: EntityRef) -> bool {
        let Some(target) = self.proj(projectile).target else {
            return false;
        };
        if !matches!(self.slot(target), Slot::Character(_)) {
            return false;
        }
        let view = &self.we(target).view;
        (view.flags & view.flag_bits.dashing()) != 0
            && world_entity::untouchable_dash(self, target, true)
    }

    pub fn hook_target_held(&mut self, projectile: EntityRef) -> bool {
        let p = self.proj(projectile);
        let (Some(locks), Some(owner), Some(target)) = (&self.locks, p.owner, p.target) else {
            return false;
        };
        locks.held_by_other(self.base_id(owner), self.base_id(target), 0)
    }

    /// libg 0x12b664c: a hooked projectile whose target another lock now holds lets it go (target
    /// 0x12a7ff8 unfollow, then 0x12b4efc release) and flies on this step. 17.456 only.
    pub fn let_go_held_hook(&mut self, projectile: EntityRef) {
        if let Some(target) = self.proj(projectile).target
            && matches!(self.slot(target), Slot::Character(_))
        {
            self.ch_mut(target).unfollow();
        }
        crate::battle::projectile::projectile_entity::release(self, projectile);
    }

    pub fn refuse_locked_hook(&mut self, projectile: EntityRef) {
        let p = self.proj(projectile);
        let target = p.target.expect("a hooked target");
        crate::refuse!(
            "{} hooked {}, which another now holds, letting it go not modelled",
            p.name(),
            self.we(target).name()
        );
    }

    pub fn refuse_hook_after_lock(&mut self, projectile: EntityRef) {
        let p = self.proj(projectile);
        let target = p.target.expect("a hooked target");
        crate::refuse!(
            "{} hooks {}, which another held during its flight and no longer does, not modelled",
            p.name(),
            self.we(target).name()
        );
    }

    pub fn hook_request(&mut self, projectile: EntityRef, unit: EntityRef, state: i32) {
        let old = self.we(unit).view.state;
        if !matches!(self.slot(unit), Slot::Character(_)) {
            panic!("class {} cannot be cast to class CharacterEntity", self.slot(unit).class_name());
        }
        character_entity::request_state(self, unit, state);
        let (tick, p, u) = (self.tick(), self.base_id(projectile), self.base_id(unit));
        self.events.drag_state_set(tick, p, u, old, state);
    }

    pub fn follow(&mut self, unit: EntityRef, projectile: EntityRef) {
        self.ch_mut(unit).follow(projectile);
    }

    pub fn put_down(&mut self, projectile: EntityRef, target: EntityRef) {
        if !matches!(self.slot(target), Slot::Character(_))
            || !self.we(target).has_movement_component()
        {
            return;
        }
        if self.in_the_air(target) {
            self.we_mut(target).view.z = 0;
            self.hook_request(projectile, target, grid_entity_state::STANDING);
            self.ch_mut(target).reset_route();
        }
    }

    /// libg Movement_stopJumpOrDash 0x1301960: a unit in the air stands, its height and route dropped.
    pub fn stop_jump_or_dash(&mut self, unit: EntityRef) {
        if self.in_the_air(unit) {
            self.ch_mut(unit).entity.view.z = 0;
            character_entity::request_state(self, unit, grid_entity_state::STANDING);
            self.ch_mut(unit).reset_route();
        }
    }

    pub fn in_the_air(&self, unit: EntityRef) -> bool {
        let we = self.we(unit);
        let state = we.view.state;
        state == grid_entity_state::JUMPING
            || (state == grid_entity_state::DASHING && we.data.jump_height >= 1)
    }

    pub fn drag_to(&mut self, owner: EntityRef, x: i32, y: i32) {
        let view = &mut self.we_mut(owner).view;
        view.x = x;
        view.y = y;
        view.z = 0;
    }
}
