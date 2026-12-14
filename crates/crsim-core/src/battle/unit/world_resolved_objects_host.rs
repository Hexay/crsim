//! The RunOnResolvedObjects host the world answers for an area effect or a character: its
//! methods dispatch on `asker`'s slot.

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::action_owner::name_of;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::run_on_resolved_objects::cone_shape::ConeShape;
use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::unit::area_effect_entity;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::battle::unit::world_entity::{self, thrown};
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::math::fixed_math;

/// Holds `world`, `action`, `asker`; built per call.
pub struct WorldResolvedObjectsHost<'a> {
    pub w: &'a mut BattleWorld,
    pub action: ActionRef,
    pub asker: EntityRef,
}

fn unhosted(slot: &Slot) -> ! {
    unreachable!("a {} has no resolved objects host", slot.class_name())
}

impl WorldResolvedObjectsHost<'_> {
    pub fn team(&self) -> i32 {
        match self.w.slot(self.asker) {
            Slot::AreaEffect(a) => a.side & 1,
            Slot::Character(c) => c.entity.side() & 1,
            slot => unhosted(slot),
        }
    }

    pub fn row_name(&self) -> String {
        match self.w.slot(self.asker) {
            Slot::AreaEffect(a) => a.data.name.clone(),
            Slot::Character(c) => c.entity.data.name.clone(),
            slot => unhosted(slot),
        }
    }

    pub fn heading(&self) -> i32 {
        match self.w.slot(self.asker) {
            Slot::AreaEffect(_) => 0,
            Slot::Character(c) => fixed_math::angle_of_vector(c.entity.view.dir_x, c.entity.view.dir_y),
            slot => unhosted(slot),
        }
    }

    pub fn x(&self) -> i32 {
        match self.w.slot(self.asker) {
            Slot::AreaEffect(a) => a.x,
            Slot::Character(c) => c.entity.view.x,
            slot => unhosted(slot),
        }
    }

    pub fn y(&self) -> i32 {
        match self.w.slot(self.asker) {
            Slot::AreaEffect(a) => a.y,
            Slot::Character(c) => c.entity.view.y,
            slot => unhosted(slot),
        }
    }

    /// The binding's owner (an area effect's
    /// own binding or `world.binding(character)`), which `schedule_on_owner` builds with.
    pub fn owner_binding(&self) -> EntityRef {
        self.asker
    }

    pub fn owner_holder(&mut self) -> EntityRef {
        match self.w.slot(self.asker) {
            Slot::AreaEffect(_) => self.asker,
            Slot::Character(_) => world_entity::action_holder(self.w, self.asker),
            slot => unhosted(slot),
        }
    }

    /// Each candidate is a
    /// MarkCandidate's entity.
    pub fn candidates(&mut self, filter: &GameObjectFilter) -> Vec<EntityRef> {
        let name = name_of(self.w, self.action);
        let (team, row_name) = (self.team(), self.row_name());
        self.w.resolver_candidates_asker(filter, team, &row_name, &name, self.asker)
    }

    pub fn candidates_cone(&mut self, filter: &GameObjectFilter, cone: &ConeShape) -> Vec<EntityRef> {
        let (x, y, heading) = (self.x(), self.y(), self.heading());
        let (team, row_name) = (self.team(), self.row_name());
        self.w.resolver_cone_candidates(x, y, heading, cone, filter, team, &row_name, self.asker)
    }

    pub fn schedule(&mut self, target: EntityRef, row: &str, cause: Option<EntityRef>, context: Option<ContextRef>) {
        let built = world_entity::build_action(self.w, target, row);
        let holder = world_entity::action_holder(self.w, target);
        action_holder::schedule_with_context(self.w, holder, built, OWN_DELAY, false, cause, context);
    }

    pub fn schedule_on_owner(&mut self, row: &str, cause: Option<EntityRef>, context: Option<ContextRef>) {
        let owner = self.owner_binding();
        let built = if self.w.as_aoe(owner).is_some() {
            let rows = self.w.actions.clone().expect("a world with action rows");
            let built = thrown(rows.build(row, &area_effect_entity::binding(self.w, owner)));
            self.w.adopt(built)
        } else {
            world_entity::build_action(self.w, owner, row)
        };
        let holder = self.owner_holder();
        action_holder::schedule_with_context(self.w, holder, built, OWN_DELAY, false, cause, context);
    }
}
