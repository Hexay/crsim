//! A projectile's area damage, impact area effects and projectiles, the cell pass and the initial collision check.

use super::{BattleWorld, Slot};
use crate::battle::battle_entity::KIND_CHARACTER;
use crate::battle::data::client_17_456;
use crate::battle::entity_holder;
use crate::battle::projectile::projectile_data::ProjectileData;
use crate::battle::projectile::projectile_entity::{self as pe, ProjectileEntity};
use crate::battle::unit::character_spawns;
use crate::battle::unit::hit_queue;
use crate::battle::unit::projectile_deflection;
use crate::battle::unit::world_entity;
use crate::battle::unit::world_events::values;
use crate::pathfinding::combat::area_damage::{Area, Outcome};
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::index::spatial_query::SpatialQuery;
use crate::pathfinding::math::fixed_math;

/// `index.query(query)`: None when no result list is free.
pub(super) fn index_query(w: &BattleWorld, query: SpatialQuery) -> Option<Vec<EntityRef>> {
    w.index.query(w, query)
}

impl BattleWorld {
    pub fn projectile_area_damaged(&mut self, projectile: EntityRef, area: &Area, outcome: &Outcome) {
        let rendered = values::outcome(self, outcome);
        let id = self.base_id(projectile);
        self.events.projectile_area_damaged(self.tick, id, area, rendered);
    }

    pub fn impact_area_effect(&mut self, projectile: EntityRef, x: i32, y: i32) {
        let p = self.proj(projectile);
        let row = p.data.spawn_area_effect_object.clone().expect("an impact area effect");
        let (side, level, name, target) = (p.side, p.packed_level, p.name(), p.target);
        let ax = character_spawns::inset(x, self.tile_map.width());
        let ay = character_spawns::inset(y, self.tile_map.height());
        let follows = world_entity::thrown(self.records().area_effect(&row)).follows_target;
        let follow = if follows { target } else { None };
        let area_effect = self
            .create_area_effect_nullable(&row, ax, ay, side, level, None, "projectile", &name, None, follow)
            .expect("an impact's area effect");
        self.aoe_mut(area_effect).cast_id = self.proj(projectile).cast_id;
        let (pid, aid) = (self.base_id(projectile), self.base_id(area_effect));
        self.events.projectile_area_effect(self.tick, pid, aid);
    }

    /// 17.456: the area effect that follows its projectile, made where the projectile stands.
    pub fn flight_area_effect(&mut self, projectile: EntityRef) {
        let p = self.proj(projectile);
        let row = p.data.spawn_area_effect_object.clone().expect("a flight area effect");
        let (side, level, name, x, y) = (p.side, p.packed_level, p.name(), p.x, p.y);
        let area_effect = self.create_area_effect_parented(
            &row,
            x,
            y,
            side,
            level,
            None,
            "flight",
            &name,
            None,
            Some(projectile),
        );
        self.aoe_mut(area_effect).cast_id = self.proj(projectile).cast_id;
        let (pid, aid) = (self.base_id(projectile), self.base_id(area_effect));
        self.events.projectile_area_effect(self.tick, pid, aid);
    }

    #[allow(clippy::explicit_counter_loop)]
    pub fn impact_projectile(&mut self, parent: EntityRef) {
        let parent_data = self.proj(parent).data.clone();
        let libg = client_17_456::plays(self.records().tables().version());
        let data: std::sync::Arc<ProjectileData> = match &parent_data.spawn_projectile {
            Some(spawned) => world_entity::thrown(self.records().projectile(spawned)),
            None => self.proj(parent).chain_projectile.clone().expect("a spawned projectile"),
        };
        if !data.unmodelled_columns.is_empty() {
            crate::refuse!(
                "{} spawns {}, which sets columns its flight does not model: [{}]",
                parent_data.name,
                data.name,
                data.unmodelled_columns.join(", ")
            );
        }
        let fan = data.spawn_count.max(1);
        let mut step = -(((fan as u32) >> 1) as i32);
        for _ in 0..fan {
            let p = self.proj(parent);
            let (aim_x, aim_y, side) = (p.aim_x, p.aim_y, p.side);
            let mut vec = [aim_x - p.start_x, aim_y - p.start_y];
            fixed_math::rotate1024(&mut vec, data.spawn_radius * step / fan);
            let projectile = ProjectileEntity::new(self, &data, side);
            let projectile = self.push(Slot::Projectile(Box::new(projectile)));
            if libg {
                self.proj_mut(projectile).chain_projectile = Some(data.clone());
            }
            if parent_data.spawn_axis_y {
                let sign = if (side & 1) == 0 { -1 } else { 1 };
                pe::launch_spawned(self, projectile, parent, aim_x, aim_y - sign * parent_data.min_distance);
            } else {
                pe::launch_spawned(self, projectile, parent, vec[0] + aim_x, vec[1] + aim_y);
            }
            entity_holder::add(self, projectile);
            self.registration_pass_spawner(projectile, parent);
            step += 1;
        }
    }

    pub fn cell_pass(&mut self, projectile: EntityRef, x: i32, y: i32, extra: i32) {
        let data = self.proj(projectile).data.clone();
        if data.projectile_radius < 1 {
            if !projectile_deflection::deflectors(self).is_empty() {
                crate::refuse!(
                    "{} passes cells without a body beside a deflecting area effect, not modelled",
                    self.proj(projectile).name()
                );
            }
            return;
        }
        let radius = data.projectile_radius + extra;
        let half_height = data.projectile_radius_y;
        let found = index_query(self, SpatialQuery::new(x, y, radius, half_height, false, true, 0, -1));
        let deflectable = (data.deflect_behaviour & ProjectileData::NO_DEFLECT) == 0
            && ((data.deflect_behaviour & ProjectileData::CHECK_ONLY_TARGET_POSITION) == 0
                || self.proj(projectile).deflections != 0);
        if deflectable {
            for deflector in projectile_deflection::listed_deflectors(self, x, y, radius, half_height) {
                if self.deflection.cell_pass_skips_expired && self.aoe(deflector).countdown < 0 {
                    continue;
                }
                if projectile_deflection::deflect(self, deflector, projectile) {
                    self.index.release(found.as_deref());
                    return;
                }
            }
        }
        let hit_id = self.next_hit_id();
        // A missing list is fatal: the pooled query answers None only when no list is free.
        for &view in found.as_deref().unwrap_or_else(|| panic!("NullPointer: cellPass's query")) {
            let entity = self.known.get(&view).copied();
            if let Some(entity) = entity
                && hit_queue::travelling_hit(self, projectile, entity, x, y, hit_id)
            {
                break;
            }
        }
        self.index.release(found.as_deref());
    }

    pub fn initial_collision_check(&mut self, projectile: EntityRef) {
        let filter = self.proj(projectile).data.initial_collision_check_filter.clone();
        let owner = self.proj(projectile).owner;
        let (Some(filter), Some(owner)) = (filter, owner) else { return };
        if self.we(owner).base.kind() != KIND_CHARACTER {
            return;
        }
        let ox = self.we(owner).view.x;
        let oy = self.we(owner).view.y;
        let team = self.we(owner).side() & 1;
        let name = self.we(owner).data.name.clone();
        let (px, py) = (self.proj(projectile).x, self.proj(projectile).y);
        let Some(found) = self.segment_query_nullable(team, &name, ox, oy, px, py, 0, Some(&filter)) else {
            return;
        };
        let hit_id = self.next_hit_id();
        for entity in found {
            if self.we(entity).base.kind() == KIND_CHARACTER
                && hit_queue::travelling_hit(self, projectile, entity, ox, oy, hit_id)
            {
                break;
            }
        }
    }
}
