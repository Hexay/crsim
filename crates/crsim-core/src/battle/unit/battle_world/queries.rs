//! Launch registration, live objects, target locks and the object/shape/centre queries.

use super::BattleWorld;
use crate::battle::entity_holder;
use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::projectile::projectile_entity;
use crate::battle::target_locks::TargetLocks;
use crate::battle::unit::entity_filter_subject::EntityFilterSubject;
use crate::battle::unit::world_entity;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::index::spatial_query::SpatialQuery;

impl BattleWorld {
    pub fn launch(&mut self, projectile: EntityRef) {
        entity_holder::add(self, projectile);
        let id = self.base_id(projectile);
        self.events.projectile_launched(self.tick, id);
        self.registration_pass(projectile);
    }

    /// `launch`, registered with `spawner`'s runs instead of the owner's (the added hook 0x12b93f4 tells the
    /// context source's holder).
    pub fn launch_spawned_by(&mut self, projectile: EntityRef, spawner: EntityRef) {
        entity_holder::add(self, projectile);
        let id = self.base_id(projectile);
        self.events.projectile_launched(self.tick, id);
        self.registration_pass_spawner(projectile, spawner);
    }

    pub fn registration_pass(&mut self, projectile: EntityRef) {
        self.registration_pass_from(projectile, None);
    }

    pub fn registration_pass_spawner(&mut self, projectile: EntityRef, spawner: EntityRef) {
        self.registration_pass_from(projectile, Some(spawner));
    }

    fn registration_pass_from(&mut self, projectile: EntityRef, spawner: Option<EntityRef>) {
        if let Some(spawner) = spawner {
            projectile_entity::projectile_registered(self, spawner, projectile);
        } else if let Some(owner) = self.proj(projectile).owner {
            world_entity::projectile_registered(self, owner, projectile);
        }
        let data = self.proj(projectile).data.clone();
        if data.homing_like() && data.pingpong_visual_time_ms < 1 {
            let (x, y) = (self.proj(projectile).x, self.proj(projectile).y);
            self.cell_pass(projectile, x, y, data.projectile_start_extra_radius);
        }
    }

    pub fn live_object(&self, id: i32) -> Option<EntityRef> {
        self.holder.entities().iter().copied().find(|e| self.base_id(*e) == id)
    }

    pub fn live_or_queued(&self, id: i32) -> Option<EntityRef> {
        if let Some(live) = self.live_object(id) {
            return Some(live);
        }
        self.holder.queued().iter().copied().find(|e| self.base_id(*e) == id)
    }

    pub fn locks(&mut self) -> &mut TargetLocks {
        self.locks.get_or_insert_with(TargetLocks::new)
    }

    pub fn lock_held_by_other(&self, owner: i32, target: i32, channel: i32) -> bool {
        self.locks.as_ref().is_some_and(|locks| locks.held_by_other(owner, target, channel))
    }

    pub fn object_query(&self, asking: EntityRef, radius: i32, filter: &GameObjectFilter) -> Vec<EntityRef> {
        self.object_query_shapes(asking, radius, filter, false)
    }

    pub fn object_query_at(
        &self,
        asking: EntityRef,
        x: i32,
        y: i32,
        radius: i32,
        filter: &GameObjectFilter,
    ) -> Vec<EntityRef> {
        let e = self.we(asking);
        self.object_query_from(x, y, e.side(), &e.data.name, radius, filter, false)
    }

    pub fn shape_query(&self, asking: EntityRef, radius: i32, filter: &GameObjectFilter) -> Vec<EntityRef> {
        self.object_query_shapes(asking, radius, filter, true)
    }

    pub fn shape_query_area(&self, area_effect: EntityRef, radius: i32, filter: &GameObjectFilter) -> Vec<EntityRef> {
        let a = self.aoe(area_effect);
        self.object_query_from(a.x, a.y, a.side, &a.data.name, radius, filter, true)
    }

    pub fn object_query_shapes(
        &self,
        asking: EntityRef,
        radius: i32,
        filter: &GameObjectFilter,
        shapes: bool,
    ) -> Vec<EntityRef> {
        let e = self.we(asking);
        let at = &e.view;
        self.object_query_from(at.x, at.y, e.side(), &e.data.name, radius, filter, shapes)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn object_query_from(
        &self,
        x: i32,
        y: i32,
        side: i32,
        asking_name: &str,
        radius: i32,
        filter: &GameObjectFilter,
        shapes: bool,
    ) -> Vec<EntityRef> {
        let found = self.index.query(self, SpatialQuery::new(x, y, radius, 0, false, shapes, 0, -1));
        let mut out = Vec::new();
        let Some(found) = found else {
            return out;
        };
        for &view in &found {
            let entity = self.entity_of(view);
            if self.subject_matches(filter, entity, side & 1, asking_name) {
                out.push(entity);
            }
        }
        self.index.release(Some(&found));
        out
    }

    pub fn centre_query(
        &self,
        asking: EntityRef,
        x: i32,
        y: i32,
        radius: i32,
        filter: &GameObjectFilter,
    ) -> Vec<EntityRef> {
        let side = self.we(asking).side() & 1;
        let name = self.we(asking).data.name.clone();
        let found = self.index.centre_query(self, x, y, radius, |view| {
            self.subject_matches(filter, self.entity_of(view), side, &name)
        });
        let mut out = Vec::new();
        let Some(found) = found else {
            return out;
        };
        for &view in &found {
            out.push(self.entity_of(view));
        }
        self.index.release(Some(&found));
        out
    }

    /// `filter.matches(entity.filterSubject(), team, name)`; its refusal is the step's.
    fn subject_matches(&self, filter: &GameObjectFilter, entity: EntityRef, team: i32, name: &str) -> bool {
        let subject = EntityFilterSubject::new(self, world_entity::filter_subject(self, entity));
        filter.matches(&subject, team, name).unwrap_or_else(|r| std::panic::panic_any(r))
    }
}
