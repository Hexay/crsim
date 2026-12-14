//! Death switches, recoil, the pushes and the target queue.
//! split: push/queue.rs holds the held reference, target queue and height samples.

mod queue;

pub use queue::*;

use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::world_events::values;
use crate::pathfinding::combat::hit_points::HitPoints;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state;
use crate::pathfinding::r#move::movement_state::MovementState;
use crate::pathfinding::r#move::pushback_queries::PushbackQueries;
use crate::pathfinding::r#move::pushback_request;

use super::{MOVEMENT_SLOT, TARGETING_SLOT, dash_reset, hidden, resume, switch_component};

/// The pushbackQueries host with a shared world (PushbackRequest reads the world beside it).
/// Gotcha: `resumeDashWindup` is recorded and run after the request, with the movement back in its
/// slot; the request's later writes (budget, target, flight) are fields the resume's state change
/// leaves alone, so the effective order is unchanged.
struct SharedPushback<'a> {
    w: &'a BattleWorld,
    me: EntityRef,
    resume: bool,
}

impl PushbackQueries for SharedPushback<'_> {
    fn ignores_pushback(&self) -> bool {
        self.w.ch(self.me).entity.data.ignore_pushback
    }

    fn buff_refuses_pushback(&self) -> bool {
        self.w.ch(self.me).entity.buffs.ignores_push_back()
    }

    fn hidden(&self) -> bool {
        hidden(self.w, self.me)
    }

    fn dash_windup_ms(&self) -> i32 {
        let c = self.w.ch(self.me);
        if c.entity.base.is_active(TARGETING_SLOT) { c.entity.targeting.dash_windup_ms } else { 0 }
    }

    fn resume_dash_windup(&mut self) {
        self.resume = true;
    }
}

/// Runs `f` on the unit's movement (out of its slot) with the shared queries, then the recorded
/// `resumeDashWindup` (CharacterEntity:402) with the movement back.
fn with_pushback<R>(
    w: &mut BattleWorld,
    me: EntityRef,
    f: impl FnOnce(&mut MovementState, &BattleWorld, &mut SharedPushback<'_>) -> R,
) -> R {
    let mut m = MovementState::new();
    super::swap_with_slot(w, me, Some(&mut m), None, None);
    let mut q = SharedPushback { w: &*w, me, resume: false };
    let r = f(&mut m, &*w, &mut q);
    let resume_windup = q.resume;
    super::swap_with_slot(w, me, Some(&mut m), None, None);
    if resume_windup {
        resume(w, me);
        if w.ch(me).entity.base.is_active(TARGETING_SLOT) {
            dash_reset(w, me);
        }
    }
    r
}

/// A pushback request on the unit's movement, view and pushback queries, then the event.
#[allow(clippy::too_many_arguments)]
pub(super) fn request(
    w: &mut BattleWorld,
    me: EntityRef,
    x: i32,
    y: i32,
    distance: i32,
    lift_gates: bool,
    attack: bool,
    subtract: bool,
    keep_longer: bool,
    even_if_hidden: bool,
) -> i32 {
    let ran = with_pushback(w, me, |m, w, q| {
        pushback_request::request(
            m, w, me, q, x, y, distance, lift_gates, attack, subtract, keep_longer, even_if_hidden,
        )
    });
    let started = ran == 1 && super::unit_ref(w, me).movement.pushback_in_flight == 1;
    pushback_event(w, me, started, x, y);
    ran
}

fn pushback_event(w: &mut BattleWorld, me: EntityRef, started: bool, x: i32, y: i32) {
    let value = values::movement_state(&super::unit_ref(w, me).movement);
    let id = w.base_id(me);
    w.events.pushback_requested(w.tick, id, started, x, y, value);
}

pub fn death_switches(w: &mut BattleWorld, me: EntityRef) {
    if w.ch(me).entity.view.movement_component {
        switch_component(w, me, MOVEMENT_SLOT, false);
    } else {
        w.ch_mut(me).entity.view.movement_active = false;
    }
}

pub fn launched(w: &mut BattleWorld, me: EntityRef, aim_x: i32, aim_y: i32) {
    recoil(w, me, aim_x, aim_y);
}

pub fn recoil(w: &mut BattleWorld, me: EntityRef, aim_x: i32, aim_y: i32) {
    let distance = w.ch(me).entity.data.attack_push_back;
    if distance < 1 {
        return;
    }
    request(w, me, aim_x, aim_y, distance, true, true, false, false, false);
}

pub fn pushed_by_area(w: &mut BattleWorld, me: EntityRef, x: i32, y: i32, distance: i32) -> bool {
    pushed_by_area_gated(w, me, x, y, distance, false)
}

pub fn pushed_by_area_damage(w: &mut BattleWorld, me: EntityRef, x: i32, y: i32, distance: i32) -> bool {
    pushed_by_area_gated(w, me, x, y, distance, true)
}

fn pushed_by_area_gated(w: &mut BattleWorld, me: EntityRef, x: i32, y: i32, distance: i32, area_damage: bool) -> bool {
    {
        let e = &w.ch(me).entity;
        if !e.view.movement_component
            || e.data.ignore_pushback
            || e.buffs.ignores_push_back()
            || !HitPoints::alive_of(e.hit_points.as_ref())
        {
            return false;
        }
    }
    if area_damage
        && (super::unit_ref(w, me).movement.pushback_in_flight != 0
            || hidden(w, me)
            || w.ch(me).entity.view.state == grid_entity_state::FOLLOWING_REMOVED_BUILDING)
    {
        return false;
    }
    switch_component(w, me, MOVEMENT_SLOT, true);
    request(w, me, x, y, distance, false, false, false, false, false);
    true
}

pub fn movement_on(w: &BattleWorld, me: EntityRef) -> bool {
    let e = &w.ch(me).entity;
    e.has_movement_component() && e.base.is_active(MOVEMENT_SLOT)
}

pub fn pushed_from(w: &mut BattleWorld, me: EntityRef, x: i32, y: i32, distance: i32) {
    request(w, me, x, y, distance, false, false, false, false, false);
}

#[allow(clippy::too_many_arguments)]
pub fn pushed_by_area_lifted(
    w: &mut BattleWorld,
    me: EntityRef,
    x: i32,
    y: i32,
    distance: i32,
    lift_gates: bool,
    subtract: bool,
    keep_longer: bool,
) {
    request(w, me, x, y, distance, lift_gates, false, subtract, keep_longer, false);
}

pub fn pushed_by_step(w: &mut BattleWorld, me: EntityRef, x: i32, y: i32, distance: i32, lift_gates: bool) {
    request(w, me, x, y, distance, lift_gates, false, false, false, false);
}

pub fn pushed_on_deploy(w: &mut BattleWorld, me: EntityRef, x: i32, y: i32, distance: i32) {
    request(w, me, x, y, distance, true, false, false, false, false);
}

pub fn pushed_by_travelling_hit(w: &mut BattleWorld, me: EntityRef, x: i32, y: i32, distance: i32, lift_gates: bool) {
    let c = w.ch(me);
    if !c.entity.view.movement_component || !c.entity.view.movement_active || c.waiting() {
        return;
    }
    request(w, me, x, y, distance, lift_gates, false, false, false, false);
}

#[allow(clippy::too_many_arguments)]
pub fn pushed_by_guard(
    w: &mut BattleWorld,
    me: EntityRef,
    x: i32,
    y: i32,
    distance: i32,
    subtract: bool,
    keep_longer: bool,
) -> i32 {
    let c = w.ch(me);
    if !c.entity.view.movement_component || !c.entity.base.is_active(MOVEMENT_SLOT) || c.waiting() {
        return -1;
    }
    push_entry(w, me, x, y, distance, false, subtract, keep_longer)
}

#[allow(clippy::too_many_arguments)]
pub fn push_entry(
    w: &mut BattleWorld,
    me: EntityRef,
    x: i32,
    y: i32,
    distance: i32,
    attack: bool,
    subtract: bool,
    keep_longer: bool,
) -> i32 {
    if super::unit_ref(w, me).movement.pushback_in_flight != 0 && !keep_longer {
        return 0;
    }
    with_pushback(w, me, |m, w, q| {
        pushback_request::set(m, w, me, q, x, y, distance, attack, subtract, keep_longer)
    });
    let started = super::unit_ref(w, me).movement.pushback_in_flight == 1;
    pushback_event(w, me, started, x, y);
    1
}
