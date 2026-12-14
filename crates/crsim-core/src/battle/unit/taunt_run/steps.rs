//! A unit's step, the step's close, the re-taunt, the forced object's
//! leave, the reach, rider, reference and capture tests, and the calls' helpers.

use super::TauntRun;
use crate::battle::action::{action_holder as ah, action_owner};
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_entity::{self, TARGETING_SLOT};
use crate::battle::unit::{buff_component, world_entity};
use crate::pathfinding::grid::pathfinding_globals;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state;
use crate::pathfinding::target::{attack_range, sight_range};

impl TauntRun {
    pub(super) fn step_unit(&mut self, w: &mut BattleWorld, _holder: EntityRef, _serial: u32, calls: &mut Vec<String>) {
        let owner = self.owner;
        if !w.we(owner).base.is_active(TARGETING_SLOT) {
            return;
        }
        if self.referenced(w) {
            return;
        }
        let view = &w.we(owner).view;
        if self.captured(w)
            || view.state == grid_entity_state::DASHING
            || w.we(owner).targeting.dash_windup_ms > 0
            || (view.flags & view.flag_bits.dashing()) != 0
        {
            return;
        }
        let forced = self.forced.expect("a forced object");
        character_entity::mark_target(w, owner, forced, 1);
        calls.push(format!("mark {} 1", w.we(forced).name()));
        self.force(w, true, calls);
    }

    pub(super) fn close_step(&mut self, w: &mut BattleWorld, _holder: EntityRef, _serial: u32, calls: &mut Vec<String>) {
        if self.referenced(w) {
            w.we_mut(self.owner).raise_lock_target();
            calls.push("raise LOCK_TARGET".to_owned());
        }
        self.report(w, calls);
    }

    pub fn retrigger(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32, instigator: Option<EntityRef>) {
        let cause = instigator.and_then(|i| ah::owner(w, i));
        let parent = cause.and_then(|c| action_owner::area_effect_parent(w, c));
        let Some(parent) = parent else {
            return;
        };
        if Some(parent) == self.forced {
            return;
        }
        if w.as_we(parent).is_none() {
            crate::refuse!(
                "{} re-taunts {} onto an object not in the battle, which is not modelled",
                self.row(w).row.name,
                w.we(self.owner).name()
            );
        }
        self.forced = Some(parent);
        self.falloff_ms = self.row(w).falloff_delay_ms;
        self.arm(w, holder, serial);
    }

    pub fn object_left(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32, left_id: i32) {
        match self.forced {
            Some(forced) if w.base_id(forced) == left_id => {}
            _ => return,
        }
        self.forced = None;
        let mut calls = Vec::new();
        self.remaining(w, 0, &mut calls);
        world_entity::taunt_drop(w, self.owner, false);
        calls.push("set_target null 0 0 0".to_owned());
        self.end(w, holder, serial, &mut calls);
        self.report(w, &calls);
    }

    pub(super) fn reach(&self, w: &BattleWorld) -> bool {
        let owner = self.owner;
        if !w.we(owner).target_view.building(w) && !self.rider(w) {
            return true;
        }
        let t = &w.we(owner).targeting;
        let cfg = &t.config;
        let mut sight = sight_range::sight_range(t);
        if pathfinding_globals::ADD_CHARACTER_RANGE_TO_RADIUS {
            sight += cfg.collision_radius;
        }
        let onto = &w.we(self.forced.expect("a forced object")).target_view;
        let me = &w.we(owner).target_view;
        let radius = onto.radius(w);
        let outer = radius + sight;
        let dx = onto.x(w) - me.x(w);
        let dy = onto.y(w) - me.y(w);
        let squared = dy.wrapping_mul(dy).wrapping_add(dx.wrapping_mul(dx));
        if (outer.wrapping_mul(outer) as u32) < (squared as u32) {
            return false;
        }
        let inner = (attack_range::min_range(t) - radius).max(0);
        (inner.wrapping_mul(inner) as u32) <= (squared as u32)
    }

    pub(super) fn rider(&self, w: &BattleWorld) -> bool {
        w.as_ch(self.owner).is_some_and(|unit| unit.parent.is_some())
    }

    pub(super) fn referenced(&self, w: &BattleWorld) -> bool {
        self.forced.is_some() && w.we(self.owner).targeting.reference == self.forced
    }

    pub(super) fn captured(&self, w: &BattleWorld) -> bool {
        let view = &w.we(self.forced.expect("a forced object")).view;
        (view.flags & view.flag_bits.captured()) != 0
    }

    pub(super) fn force(&mut self, w: &mut BattleWorld, skip_recheck: bool, calls: &mut Vec<String>) {
        let forced = self.forced.expect("a forced object");
        world_entity::taunt_reference(w, self.owner, forced, skip_recheck);
        calls.push(format!("set_target {} 0 0 {}", w.we(forced).name(), i32::from(skip_recheck)));
        w.we_mut(self.owner).raise_lock_target();
        calls.push("raise LOCK_TARGET".to_owned());
        self.remaining(w, self.duration_ms, calls);
    }

    pub(super) fn buff(&mut self, w: &mut BattleWorld, buff: Option<&str>, calls: &mut Vec<String>) {
        let Some(buff) = buff else {
            return;
        };
        let forced = self.forced.expect("a forced object");
        world_entity::taunt_buff(w, self.owner, buff, self.duration_ms, forced);
        let f = w.we(forced);
        calls.push(format!(
            "apply_buff {} {} level {} source {} side {}",
            buff,
            self.duration_ms,
            f.packed_level,
            f.name(),
            f.side()
        ));
    }

    pub(super) fn remaining(&mut self, w: &mut BattleWorld, ms: i32, calls: &mut Vec<String>) {
        w.we_mut(self.owner).targeting.retarget_cooldown_ms = ms.max(0);
        calls.push(format!("remaining {ms}"));
    }

    pub(super) fn drop(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32, calls: &mut Vec<String>) {
        self.remaining(w, 0, calls);
        world_entity::taunt_drop(w, self.owner, false);
        calls.push("set_target null 0 0 0".to_owned());
        self.end(w, holder, serial, calls);
    }

    pub(super) fn end(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32, calls: &mut Vec<String>) {
        if self.is_finished(w, holder, serial) {
            return;
        }
        self.finish(w, holder, serial);
        calls.push("finish".to_owned());
        let taunt = self.row(w);
        if !taunt.remove_buff_on_death {
            return;
        }
        for buff in [&taunt.valid_target_buff, &taunt.invalid_target_buff].into_iter().flatten() {
            buff_component::remove_row(w, self.owner, buff);
            calls.push(format!("remove_buff {buff}"));
        }
    }

    pub(super) fn report(&mut self, w: &mut BattleWorld, calls: &[String]) {
        match self.forced {
            Some(forced) => {
                world_entity::taunt_stepped(w, self.owner, forced, self.duration_ms, self.falloff_ms, calls);
            }
            None => {
                // world_entity::taunt_stepped takes a present object; the event renders a null one.
                let (tick, id) = (w.tick(), w.base_id(self.owner));
                w.events.taunt_stepped(tick, id, None, self.duration_ms, self.falloff_ms, calls);
            }
        }
    }
}
