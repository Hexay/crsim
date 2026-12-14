//! Capture tags, the rolling projectile's passes and the capture run's world calls.

use super::{BattleWorld, ROLL_BLOCKING_CELL, Slot};
use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::spawn::spawn_host;
use crate::battle::unit::buff_component;
use crate::battle::unit::character_entity;
use crate::battle::unit::entity_filter_subject::EntityFilterSubject;
use crate::battle::unit::projectile_deflection;
use crate::battle::unit::world_entity;
use crate::pathfinding::grid::tile_map::CELL_UNITS;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state;

impl BattleWorld {
    pub fn capture_tags(&mut self) -> i64 {
        let f = &self.flag_bits;
        f.no_dash() | f.building_death_spawn_find_location() | f.ability_disabled() | f.captured()
    }

    pub fn capture_hold_tags(&mut self) -> i64 {
        let f = &self.flag_bits;
        f.no_move() | f.no_summon() | f.no_attack()
    }

    pub fn roll_deflection_pass(&mut self, projectile: EntityRef) {
        if self.proj(projectile).data.custom_deflect_action.is_none()
            && !projectile_deflection::deflectors(self).is_empty()
        {
            crate::refuse!(
                "{} rolls beside a deflecting area effect without its own deflection action, which \
                 is not modelled",
                self.proj(projectile).name()
            );
        }
        let p = self.proj(projectile);
        let (x, y, z) = (p.x, p.y, p.z);
        projectile_deflection::deflect_pass(self, projectile, x, y, z);
    }

    pub fn roll_blocked(&mut self, x: i32, y: i32) -> bool {
        if (x | y) < 0 || x >= self.tile_map.width_units() || y >= self.tile_map.height_units() {
            return true;
        }
        let col = (x / CELL_UNITS) & !1;
        let row = (y / CELL_UNITS) & !1;
        for j in 0..2 {
            for i in 0..2 {
                if self.grid.tiles(col + i, row + j) == ROLL_BLOCKING_CELL {
                    return true;
                }
            }
        }
        false
    }

    pub fn roll_query(
        &mut self,
        projectile: EntityRef,
        radius: i32,
        filter: &GameObjectFilter,
    ) -> Vec<EntityRef> {
        let p = self.proj(projectile);
        let (x, y, side, name) = (p.x, p.y, p.side, p.data.name.clone());
        self.object_query_from(x, y, side, &name, radius, filter, true)
    }

    pub fn roll_buff(
        &mut self,
        projectile: EntityRef,
        target: EntityRef,
        buff: &str,
        time_ms: i32,
    ) {
        let (tick, p, t) = (self.tick(), self.base_id(projectile), self.base_id(target));
        self.events.roll_buffed(tick, p, t, buff, time_ms);
        let data = world_entity::thrown(self.records().buff(buff));
        let (level, side) = (self.proj(projectile).packed_level, self.proj(projectile).side);
        buff_component::apply(self, target, data, time_ms, level, Some(projectile), side);
    }

    pub fn listed_and_alive(&mut self, id: i32) -> bool {
        self.listed_alive(id)
    }

    pub fn live_entity(&mut self, id: i32) -> Option<EntityRef> {
        self.live_object(id).filter(|e| self.as_we(*e).is_some())
    }

    pub fn capture_query(
        &mut self,
        projectile: EntityRef,
        radius: i32,
        filter: &GameObjectFilter,
    ) -> Vec<EntityRef> {
        let p = self.proj(projectile);
        let (x, y, side, name) = (p.x, p.y, p.side, p.data.name.clone());
        self.object_query_from(x, y, side, &name, radius, filter, false)
    }

    pub fn capture_passes(
        &mut self,
        projectile: EntityRef,
        unit: EntityRef,
        filter: &GameObjectFilter,
    ) -> bool {
        let p = self.proj(projectile);
        let subject = EntityFilterSubject::new(self, world_entity::filter_subject(self, unit));
        filter
            .matches(&subject, p.side & 1, &p.data.name)
            .unwrap_or_else(|r| std::panic::panic_any(r))
    }

    pub fn capture_buff(&mut self, owner: EntityRef, unit: EntityRef, buff: &str, time_ms: i32) {
        let data = world_entity::thrown(self.records().buff(buff));
        let (level, side) = (spawn_host::packed_level(self, owner), spawn_host::side(self, owner));
        buff_component::apply_with_parent(
            self,
            unit,
            data,
            time_ms,
            level,
            Some(owner),
            side,
            Some(owner),
        );
    }

    pub fn tagged_hidden(&mut self, unit: EntityRef) -> bool {
        let view = &self.we(unit).view;
        (view.flags & view.flag_bits.hidden()) != 0
    }

    pub fn capture_tagged(&mut self, unit: EntityRef, without_buff: bool) {
        if without_buff && self.we(unit).data.spawn_character.is_some() {
            crate::refuse!(
                "{} is captured without a buff and has a spawner, not modelled",
                self.we(unit).name()
            );
        }
        let tags = if without_buff {
            self.capture_tags() | self.capture_hold_tags()
        } else {
            self.capture_tags()
        };
        self.we_mut(unit).raise_capture_tags(tags);
    }

    pub fn capture_faced(&mut self, owner: &str, unit: EntityRef, to_x: i32, to_y: i32) {
        let character = self.captured(owner, unit);
        self.ch_mut(character).face_toward(to_x, to_y);
    }

    pub fn capture_dragged(
        &mut self,
        owner: &str,
        unit: EntityRef,
        x: i32,
        y: i32,
        to_x: i32,
        to_y: i32,
    ) {
        let character = self.captured(owner, unit);
        self.ch_mut(character).warp_to(x, y);
        self.ch_mut(character).face_toward(to_x, to_y);
    }

    pub fn capture_put_on(
        &mut self,
        owner: &str,
        unit: EntityRef,
        x: i32,
        y: i32,
        height_modifier: i32,
        height_modifier_cap: i32,
    ) {
        let character = self.captured(owner, unit);
        self.ch_mut(character).warp_to(x, y);
        if self.we(character).has_movement_component() {
            if self.in_the_air(unit) {
                self.we_mut(unit).view.z = 0;
                character_entity::request_state(self, character, grid_entity_state::STANDING);
            }
            // The put-down's route reset and the drag's own are the same reset.
            self.ch_mut(character).reset_route();
            if height_modifier != 0 {
                self.we_mut(character).start_layering();
                self.we_mut(character).push_height(height_modifier, height_modifier_cap);
            }
        }
    }

    pub fn captured(&self, owner: &str, unit: EntityRef) -> EntityRef {
        if !matches!(self.slot(unit), Slot::Character(_)) {
            crate::refuse!(
                "{} captures {}, not a character, not modelled",
                owner,
                self.we(unit).name()
            );
        }
        unit
    }
}
