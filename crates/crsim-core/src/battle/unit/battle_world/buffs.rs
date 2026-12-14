//! Area and projectile buffs, chain targets and spawned buffs.

use std::sync::Arc;
use super::{AREA_EFFECT_BUFF_LIMIT, BattleWorld};
use crate::battle::projectile::projectile_entity;
use crate::battle::projectile::projectile_flight::AskerViews;
use crate::battle::spawn::spawn_host;
use crate::battle::unit::area_effect_entity;
use crate::battle::unit::buff_component;
use crate::battle::unit::buff_data::BuffData;
use crate::battle::unit::combat_gate::WorldViews;
use crate::battle::unit::world_entity::{passed_by, thrown, untouchable, untouchable_dash};
use crate::pathfinding::combat::hit_points::HitPoints;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state::WAITING_TO_DEPLOY;
use crate::pathfinding::index::shape_tests;
use crate::pathfinding::math::fixed_math;

impl BattleWorld {
    pub fn buff_data(&mut self, name: &str) -> Arc<BuffData> {
        let buff = thrown(self.records().buff(name));
        if !buff.unmodelled_columns.is_empty() {
            crate::refuse!(
                "the buff {} sets columns not modelled: [{}]",
                name,
                buff.unmodelled_columns.join(", ")
            );
        }
        buff
    }

    pub fn area_buff(&mut self, area_effect: EntityRef, radius: i32, time: i32) {
        let row = self.aoe(area_effect).data.buff.clone().expect("an area effect with a buff");
        let buff = self.buff_data(&row);
        let (x, y, packed_level, side) = {
            let a = self.aoe(area_effect);
            (a.x, a.y, a.packed_level, a.side)
        };
        let targets = self.buff_targets(
            x,
            y,
            radius,
            &buff,
            AREA_EFFECT_BUFF_LIMIT,
            &mut |w, target| area_effect_entity::buff_reaches(w, area_effect, target),
        );
        let ids = self.ids(&targets);
        let area_id = self.base_id(area_effect);
        self.events.area_buff(self.tick, area_id, &buff, time, &ids);
        let parent = buff.controlled_by_parent.then_some(area_effect);
        for target in targets {
            buff_component::apply_with_parent(
                self,
                target,
                buff.clone(),
                time,
                packed_level,
                Some(area_effect),
                side,
                parent,
            );
        }
    }

    pub fn projectile_area_buff(&mut self, projectile: EntityRef, x: i32, y: i32) {
        let data = self.proj(projectile).data.clone();
        let buff = self.buff_data(data.target_buff.as_deref().expect("a projectile with a target buff"));
        let packed_level = self.proj(projectile).packed_level;
        let time = data.buff_time(packed_level);
        let targets = self.buff_targets(
            x,
            y,
            data.radius,
            &buff,
            data.maximum_targets,
            &mut |w, target| w.projectile_buff_reaches(projectile, target),
        );
        let ids = self.ids(&targets);
        let projectile_id = self.base_id(projectile);
        self.events.projectile_buff(self.tick, projectile_id, &buff, time, &ids);
        let side = self.proj(projectile).side;
        for target in self.with_buff_mates(targets, &buff) {
            buff_component::apply(self, target, buff.clone(), time, packed_level, Some(projectile), side);
        }
    }

    pub fn starting_buff(&mut self, unit: EntityRef) {
        let data = self.we(unit).data.clone();
        let buff = self.buff_data(data.starting_buff.as_deref().expect("a unit with a starting buff"));
        let (packed_level, side) = {
            let u = self.we(unit);
            (u.packed_level, u.side())
        };
        let time = data.starting_buff_time_ms;
        buff_component::apply(self, unit, buff, time, packed_level, Some(unit), side);
    }

    pub fn not_attacking_buff(&mut self, unit: EntityRef, time: i32) {
        let row = self.we(unit).data.buff_when_not_attacking.clone();
        let buff = self.buff_data(row.as_deref().expect("a unit with a buff when not attacking"));
        let (packed_level, side) = {
            let u = self.we(unit);
            (u.packed_level, u.side())
        };
        buff_component::apply(self, unit, buff, time, packed_level, Some(unit), side);
    }

    pub fn projectile_target_buff(&mut self, projectile: EntityRef, target: EntityRef) {
        let data = self.proj(projectile).data.clone();
        let buff = self.buff_data(data.target_buff.as_deref().expect("a projectile with a target buff"));
        let (packed_level, side) = {
            let p = self.proj(projectile);
            (p.packed_level, p.side)
        };
        let time = data.buff_time(packed_level);
        let mut targets = Vec::new();
        if data.apply_buff_even_if_immune_to_damage || !untouchable_dash(self, target, false) {
            buff_component::apply(self, target, buff.clone(), time, packed_level, Some(projectile), side);
            targets = vec![target];
        }
        let ids = self.ids(&targets);
        let projectile_id = self.base_id(projectile);
        self.events.projectile_buff(self.tick, projectile_id, &buff, time, &ids);
    }

    pub fn chain_target(&mut self, projectile: EntityRef) -> Option<EntityRef> {
        let radius = self.proj(projectile).data.chained_hit_radius;
        let mut best = i32::MAX;
        let mut chosen = None;
        for entity in self.present.clone() {
            let rejected = {
                let p = self.proj(projectile);
                let e = self.we(entity);
                (e.side() & 1) == (p.side & 1)
                    || (e.view.flags & e.view.flag_bits.untargetable()) != 0
                    || p.hit_ids.contains(&e.base.id())
                    || e.hit_points.is_none()
            };
            if rejected {
                continue;
            }
            let asker = projectile_entity::asker_view(self, projectile);
            let asker_view = projectile_entity::area_owner_view(self, projectile);
            let view = self.we(entity).target_view.clone();
            if !view.accepts_attacker(&AskerViews::new(self, asker, asker_view), Some(asker), false) {
                continue;
            }
            let (px, py) = {
                let p = self.proj(projectile);
                (p.x, p.y)
            };
            let e = &self.we(entity).view;
            let d = fixed_math::guarded_distance(px - e.x, py - e.y);
            if d < radius && d < best {
                best = d;
                chosen = Some(entity);
            }
        }
        chosen
    }

    pub fn projectile_buff_reaches(&self, projectile: EntityRef, target: EntityRef) -> bool {
        let p = self.proj(projectile);
        let data = &p.data;
        let same_team = ((p.side & 1) == 0) == ((self.we(target).side() & 1) == 0);
        if !same_team && data.only_own_troops {
            return false;
        }
        if same_team && data.only_enemies {
            return false;
        }
        if !HitPoints::alive_of(self.we(target).hit_points.as_ref()) {
            return false;
        }
        if untouchable(self, target) {
            return false;
        }
        if passed_by(self, target, false) {
            return false;
        }
        self.we(target).view.state != WAITING_TO_DEPLOY
    }

    /// Gotcha: `reaches` is tested twice for a target that passes the circle; kept, as the area
    /// effect's test logs.
    pub fn buff_targets(
        &mut self,
        x: i32,
        y: i32,
        radius: i32,
        buff: &Arc<BuffData>,
        limit: i32,
        reaches: &mut dyn FnMut(&mut BattleWorld, EntityRef) -> bool,
    ) -> Vec<EntityRef> {
        let damaging = match &buff.per_hit {
            Some(p) => p.damage > 0,
            None => buff_component::damage_per_second(buff, 0) > 0,
        };
        let mut tower_taken = false;
        let mut targets = Vec::new();
        for entity in self.present.clone() {
            if targets.len() as i32 >= limit {
                break;
            }
            if !shape_tests::within_circle_shape(&WorldViews::new(self), entity, x, y, radius)
                || !reaches(self, entity)
            {
                continue;
            }
            let view = self.we(entity).target_view.clone();
            let tower_flag = view.tower_flag(&WorldViews::new(self));
            if tower_flag {
                let skip = damaging && tower_taken;
                tower_taken |= damaging;
                if skip {
                    continue;
                }
            }
            if !reaches(self, entity) {
                continue;
            }
            targets.push(entity);
        }
        targets
    }

    pub fn next_buff_key(&mut self) -> String {
        self.buff_keys += 1;
        format!("buff_{}", self.buff_keys)
    }

    pub fn spawn_buff(
        &mut self,
        owner: EntityRef,
        action: &str,
        buff: &str,
        time_ms: i32,
        source: EntityRef,
    ) {
        self.spawn_buff_with_parent(owner, action, buff, time_ms, source, None);
    }

    pub fn spawn_buff_parented(
        &mut self,
        owner: EntityRef,
        action: &str,
        buff: &str,
        time_ms: i32,
        source: EntityRef,
        parent: EntityRef,
    ) {
        self.spawn_buff_with_parent(owner, action, buff, time_ms, source, Some(parent));
    }

    /// The spawned buff's body with an optional parent (the five-argument overload passes none).
    fn spawn_buff_with_parent(
        &mut self,
        owner: EntityRef,
        action: &str,
        buff: &str,
        time_ms: i32,
        source: EntityRef,
        parent: Option<EntityRef>,
    ) {
        let data = self.buff_data(buff);
        let (owner_id, source_id) = (self.base_id(owner), self.base_id(source));
        let packed_level = spawn_host::packed_level(self, source);
        self.events.buff_spawned(self.tick, owner_id, action, &data, time_ms, packed_level, source_id);
        let side = spawn_host::side(self, source);
        let source = Some(source);
        buff_component::apply_by_own_action(self, owner, data, time_ms, packed_level, source, side, parent);
    }

    /// Entity ids, as the observer events take a list of entities.
    pub(super) fn ids(&self, entities: &[EntityRef]) -> Vec<i32> {
        entities.iter().map(|e| self.base_id(*e)).collect()
    }
}
