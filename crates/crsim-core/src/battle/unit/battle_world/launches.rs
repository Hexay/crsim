//! Chain hops, unit launches, a projectile's hit on its target, the spawn push and clearing.

use std::sync::Arc;

use super::impacts::index_query;
use super::{BattleWorld, Slot};
use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::projectile::projectile_data::ProjectileData;
use crate::battle::projectile::projectile_entity::{self as pe, ProjectileEntity};
use crate::battle::projectile::projectile_launcher;
use crate::battle::unit::character_entity::{self, MOVEMENT_SLOT};
use crate::battle::unit::world_entity;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::index::spatial_query::SpatialQuery;

impl BattleWorld {
    /// `new ProjectileEntity(this, data, side)`, given its slot.
    fn new_projectile(&mut self, data: &Arc<ProjectileData>, side: i32) -> EntityRef {
        let projectile = ProjectileEntity::new(self, data, side);
        self.push(Slot::Projectile(Box::new(projectile)))
    }

    pub fn launch_chain_hop(
        &mut self,
        launcher: EntityRef,
        data: &Arc<ProjectileData>,
        target: EntityRef,
    ) -> EntityRef {
        let side = self.we(launcher).side();
        let projectile = self.new_projectile(data, side);
        projectile_launcher::launch_at(self, projectile, launcher, target);
        self.launch(projectile);
        projectile
    }

    pub fn launch_chain_hop_from(
        &mut self,
        launcher: EntityRef,
        data: &Arc<ProjectileData>,
        target: EntityRef,
        sx: i32,
        sy: i32,
        sz: i32,
    ) -> EntityRef {
        let side = self.we(launcher).side();
        let projectile = self.new_projectile(data, side);
        projectile_launcher::launch_thrown(self, projectile, launcher, target, sx, sy, sz);
        self.launch(projectile);
        projectile
    }

    pub fn re_roll_projectile(&mut self, action: &str, row: &str) -> Arc<ProjectileData> {
        let data = world_entity::thrown(self.records().projectile(row));
        if !data.unmodelled_columns.is_empty() {
            crate::refuse!(
                "{action} rolls in {row}, which sets columns its flight does not model: [{}]",
                data.unmodelled_columns.join(", ")
            );
        }
        data
    }

    #[allow(clippy::too_many_arguments)]
    pub fn launch_from_unit(
        &mut self,
        unit: EntityRef,
        data: &Arc<ProjectileData>,
        sx: i32,
        sy: i32,
        sz: i32,
        hx: i32,
        hy: i32,
    ) -> EntityRef {
        let side = self.we(unit).side();
        let projectile = self.new_projectile(data, side);
        let play = self.ch(unit).deploy_index;
        pe::launch_from_unit(self, projectile, unit, play, sx, sy, sz, hx, hy);
        self.launch(projectile);
        projectile
    }

    pub fn launch_at(&mut self, launcher: EntityRef, data: &Arc<ProjectileData>, friend: EntityRef) {
        let side = self.we(launcher).side();
        let projectile = self.new_projectile(data, side);
        projectile_launcher::launch_at(self, projectile, launcher, friend);
        self.launch(projectile);
    }

    pub fn on_hit_target(&mut self, projectile: EntityRef, target: EntityRef) {
        let name = self.proj(projectile).data.on_hit_target_action.clone().expect("an on-hit action");
        let action = world_entity::build_action(self, target, &name);
        let holder = world_entity::action_holder(self, target);
        let instigator = pe::action_holder(self, projectile);
        action_holder::schedule_caused(self, holder, action, OWN_DELAY, false, Some(instigator));
    }

    pub fn spawn_push(&mut self, unit: EntityRef) {
        let data = self.we(unit).data.clone();
        let x = self.we(unit).view.x;
        let y = self.we(unit).view.y;
        let radius = data.spawn_pushback;
        let distance = data.spawn_pushback_radius;
        let ground = !data.attacks_air || data.attacks_ground;
        let air = data.attacks_air;
        let mut found: Vec<EntityRef> = Vec::new();
        let mut pushed: Vec<EntityRef> = Vec::new();
        let views = index_query(self, SpatialQuery::new(x, y, radius, 0, false, false, 0, -1));
        if let Some(views) = &views {
            for &view in views {
                found.push(self.entity_of(view));
            }
            self.index.release(Some(views));
        }
        let side = self.we(unit).side();
        for &entity in &found {
            if !self.we(entity).view.alive || self.we(entity).side() == side {
                continue;
            }
            if self.we(entity).data.air && !(air && ground) {
                continue;
            }
            if world_entity::hidden(self, entity) {
                continue;
            }
            if self.as_ch(entity).is_none_or(|c| !c.entity.base.is_active(MOVEMENT_SLOT)) {
                continue;
            }
            character_entity::pushed_on_deploy(self, entity, x, y, distance);
            pushed.push(entity);
        }
        let found_ids: Vec<i32> = found.iter().map(|e| self.base_id(*e)).collect();
        let pushed_ids: Vec<i32> = pushed.iter().map(|e| self.base_id(*e)).collect();
        let unit_id = self.base_id(unit);
        self.events.deploy_pushed(self.tick, unit_id, radius, distance, &found_ids, &pushed_ids);
    }

    pub fn area_effect_on_hit(&mut self, unit: EntityRef) {
        let e = self.we(unit);
        let row = e.data.area_effect_on_hit.clone().expect("an area effect on hit");
        let (x, y, side, level, name) = (e.view.x, e.view.y, e.side(), e.packed_level, e.name().to_owned());
        self.create_area_effect_parented(&row, x, y, side, level, None, "area_effect_on_hit", &name, None, None);
    }
}
