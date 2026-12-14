//! The tick's entity lists and the id counters.

use super::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

impl BattleWorld {
    pub fn present(&self) -> Vec<EntityRef> {
        self.present.clone()
    }

    pub fn present_now(&self) -> &[EntityRef] {
        &self.present
    }

    pub fn present_listed(&self) -> Vec<EntityRef> {
        let mut listed = Vec::with_capacity(self.present.len());
        for &entity in &self.present {
            if self.known.contains_key(&entity) {
                listed.push(entity);
            }
        }
        listed
    }

    pub fn projectiles(&self) -> Vec<EntityRef> {
        self.projectiles.clone()
    }

    /// For a caller that knows the view is listed.
    pub fn entity_of(&self, view: EntityRef) -> EntityRef {
        match self.entity_of_nullable(view) {
            Some(entity) => entity,
            None => panic!("view {view:?} has left the battle"),
        }
    }

    /// None once it has left.
    pub fn entity_of_nullable(&self, view: EntityRef) -> Option<EntityRef> {
        self.known.get(&view).copied()
    }

    pub fn next_hit_id(&mut self) -> i32 {
        self.hit_counter += 1;
        self.hit_counter
    }

    pub fn next_projectile_group_id(&mut self) -> i32 {
        self.projectile_group_counter += 1;
        self.projectile_group_counter
    }

    /// Observers are `self.events` (conventions "Battle"): this only starts the listening. The one
    /// observer, the event log, answers `wantsChampionViews` with the default false.
    pub fn add_observer(&mut self) {
        self.events.listen();
        self.champion_views_wanted |= false;
    }
}
