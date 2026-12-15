//! The holder passes (prePass, entityRemoved,
//! afterPostHooks, postPass), the ground/air forces, area pushes and the listed test. The
//! `HolderPasses` impl in holder_impl.rs calls these.

use std::sync::Arc;

use super::arena::SlotViews;
use super::{BattleWorld, Slot};
use crate::battle::unit::character_entity;
use crate::battle::unit::hit_queue;
use crate::battle::unit::projectile_deflection;
use crate::battle::unit::world_entity;
use crate::pathfinding::grid::footprint_overlay;
use crate::pathfinding::grid_entities::EntityRef;

impl BattleWorld {
    pub fn pre_pass(&mut self, tick: i32, snapshot: &[EntityRef]) {
        self.tick = tick;
        self.present.clear();
        self.views.clear();
        self.projectiles.clear();
        for &entity in snapshot {
            if let Some(e) = self.world_entity_mut(entity) {
                e.begin_tick();
                self.present.push(entity);
                self.views.push(entity);
            } else if let Slot::Projectile(_) = self.slot(entity) {
                self.projectiles.push(entity);
            }
        }
        for &entity in &self.present {
            self.known.insert(entity, entity);
        }
        self.pre_passes += 1;
        let pass = self.pre_passes;
        self.arrivals.clear();
        for i in 0..self.present.len() {
            let entity = self.present[i];
            let e = self.we_mut(entity);
            if e.listed_pass != pass - 1 {
                self.arrivals.push(entity);
            }
            self.we_mut(entity).listed_pass = pass;
        }
        // Taken out, not cloned: the candidate pass reads only the lists it is handed.
        let (present, arrivals) = (std::mem::take(&mut self.present), std::mem::take(&mut self.arrivals));
        for &entity in &present {
            world_entity::register_candidates_pass(self, entity, &present, &arrivals, pass);
        }
        (self.present, self.arrivals) = (present, arrivals);
        self.index.rebuild(&SlotViews(&self.slots), &self.views);
        projectile_deflection::index_deflectors(self, snapshot);
        let grid = Arc::make_mut(&mut self.grid);
        footprint_overlay::build_overlay(grid, &self.views, &SlotViews(&self.slots));
        grid.change_flags = grid.changed;
        if let Some(mut locks) = self.locks.take() {
            locks.pre_pass(|id| self.listed_alive(id));
            self.locks = Some(locks);
        }
        if self.events.listening() {
            let ids = self.ids(&self.present);
            self.events.after_pre_pass(self.tick, &ids);
        }
    }

    pub fn entity_removed(&mut self, removed: EntityRef) {
        if let Slot::AreaEffect(_) = self.slot(removed) {
            let id = self.base_id(removed);
            self.events.area_effect_removed(self.tick, id);
            return;
        }
        if self.as_we(removed).is_none() {
            return;
        }
        let gone = removed;
        self.known.remove(&gone);
        self.we_mut(gone).leave();
        let known: Vec<EntityRef> = self.known.values().copied().collect();
        for entity in known {
            world_entity::forget(self, entity, gone);
        }
        for waiting in self.holder.queued().to_vec() {
            if self.as_we(waiting).is_some() && !self.known.contains_key(&waiting) {
                world_entity::forget(self, waiting, gone);
            }
        }
        let id = self.base_id(gone);
        self.events.entity_removed(self.tick, id);
        if self.as_ch(gone).is_some() {
            if let Some(source) = character_entity::leave_group(self, gone) {
                let source_id = self.base_id(source);
                self.events.group_unlinked(self.tick, source_id, id);
            }
            if character_entity::leave_chain(self, gone) {
                self.events.chain_unlinked(self.tick, id);
            }
        }
    }

    pub fn after_post_hooks(&mut self) {
        hit_queue::drain_typed_hits(self);
        if self.events.listening() {
            let present = self.ids(&self.present);
            let projectiles = self.ids(&self.projectiles);
            self.events.after_post_hooks(self.tick, &present, &projectiles);
        }
    }

    /// 17.456 (`late_drain`) only: see `HolderPasses::drain_again`.
    pub fn drain_again(&mut self) -> bool {
        if !self.hits.late_drain || self.hits.queued_hits.is_empty() {
            return false;
        }
        hit_queue::late_drain(self);
        true
    }

    pub fn post_pass(&mut self, _tick: i32) {
        if self.hits.late_drain {
            hit_queue::late_drain(self);
        }
        // Native-derived, F8 (crafted 120221): a spawn pushed by a unit the end screen's circle killed this tick.
        self.run_mode_spawns_in_post_pass();
        if let Some(locks) = &mut self.locks {
            locks.post_pass();
        }
        Arc::make_mut(&mut self.grid).swap();
        self.index.clear();
        self.deflection.clear();
    }

    pub fn tick(&self) -> i32 {
        self.tick
    }

    /// The step count (libg battle +8 +0x60): the battle tick plus the steps an Augment pause held it.
    pub fn step_tick(&self) -> i32 {
        self.tick + self.augment.as_ref().map_or(0, |a| a.paused_steps())
    }

    pub fn force_is_ground(&self) -> i64 {
        self.flag_bits.force_is_ground()
    }

    pub fn force_is_air(&self) -> i64 {
        self.flag_bits.force_is_air()
    }

    pub fn push_by_area(&mut self, victim: EntityRef, from_x: i32, from_y: i32, distance: i32) -> bool {
        self.as_ch(victim).is_some()
            && character_entity::pushed_by_area_damage(self, victim, from_x, from_y, distance)
    }

    pub fn listed_alive(&self, id: i32) -> bool {
        let Some(entity) = self.live_object(id) else {
            return false;
        };
        if let Some(world) = self.as_we(entity)
            && let Some(hp) = &world.hit_points
        {
            return hp.hit_points > 0;
        }
        true
    }
}
