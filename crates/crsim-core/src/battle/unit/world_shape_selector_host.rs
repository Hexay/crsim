//! The ShapeSelector host the world answers. Area effects and characters each host a selector;
//! `around` and ShapeSelectorHost's owner point dispatch on `owner`'s slot.

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::shape_selector::{CLOSEST, HIGHEST_CURRENT_HP_INCLUDE_SHIELDS};
use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::battle::unit::world_entity;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::math::fixed_math::{self, INT_MAX};

/// The world, and `owner`, the entity hosting the selector.
pub struct WorldShapeSelectorHost<'a> {
    pub w: &'a mut BattleWorld,
    pub owner: EntityRef,
}

impl WorldShapeSelectorHost<'_> {
    pub fn around(&mut self, radius: i32, filter: &GameObjectFilter) -> Vec<EntityRef> {
        match self.w.slot(self.owner) {
            Slot::AreaEffect(_) => self.w.shape_query_area(self.owner, radius, filter),
            _ => self.w.shape_query(self.owner, radius, filter),
        }
    }

    pub fn owner_x(&self) -> i32 {
        match self.w.slot(self.owner) {
            Slot::AreaEffect(a) => a.x,
            _ => self.w.we(self.owner).view.x,
        }
    }

    pub fn owner_y(&self) -> i32 {
        match self.w.slot(self.owner) {
            Slot::AreaEffect(a) => a.y,
            _ => self.w.we(self.owner).view.y,
        }
    }

    pub fn tick(&self) -> i32 {
        self.w.tick()
    }

    pub fn collect(&mut self, radius: i32, filter: &GameObjectFilter) -> Vec<i32> {
        let mut ids = Vec::new();
        for entity in self.around(radius, filter) {
            ids.push(self.w.base_id(entity));
        }
        ids
    }

    /// `(WorldEntity) world.liveObject(id)`.
    fn live(&self, id: i32) -> EntityRef {
        let entity = self.w.live_object(id).expect("a live object");
        assert!(self.w.as_we(entity).is_some(), "object {id} is not a WorldEntity");
        entity
    }

    pub fn score(&mut self, id: i32, mode: i32) -> i32 {
        let object = self.live(id);
        if mode == CLOSEST {
            let view = &self.w.we(object).view;
            return INT_MAX ^ fixed_math::squared_distance(self.owner_x(), self.owner_y(), view.x, view.y);
        }
        let Some(hit_points) = &self.w.we(object).hit_points else {
            return 0;
        };
        if mode == HIGHEST_CURRENT_HP_INCLUDE_SHIELDS {
            hit_points.hit_points + hit_points.shield
        } else {
            hit_points.hit_points
        }
    }

    pub fn holder(&mut self, id: i32) -> EntityRef {
        let object = self.live(id);
        world_entity::action_holder(self.w, object)
    }

    pub fn schedule(&mut self, target_id: i32, action: &str, cause: Option<EntityRef>, context: Option<ContextRef>) {
        let target = self.live(target_id);
        let built = world_entity::build_action(self.w, target, action);
        let holder = world_entity::action_holder(self.w, target);
        action_holder::schedule_with_context(self.w, holder, built, OWN_DELAY, false, cause, context);
    }

    pub fn x(&mut self, id: i32) -> i32 {
        let object = self.live(id);
        self.w.we(object).view.x
    }

    pub fn y(&mut self, id: i32) -> i32 {
        let object = self.live(id);
        self.w.we(object).view.y
    }
}
