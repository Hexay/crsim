//! The pushback-query, movement-request and dasher hosts.
//! grid_hosts/held.rs holds the held-component helpers every call into the unit's
//! `GridStateSetter` goes through.

mod held;

pub use held::*;

use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::r#move::dash_start;
use crate::pathfinding::r#move::movement_requests::MovementRequests;
use crate::pathfinding::r#move::movement_state::MovementState;
use crate::pathfinding::r#move::pushback_queries::PushbackQueries;
use crate::pathfinding::r#move::speed_budget;
use crate::pathfinding::target::range_test;
use crate::pathfinding::target::targeting_state::TargetingState;

use super::{MOVEMENT_SLOT, TARGETING_SLOT};

/// The unit's `pushbackQueries` host.
pub struct PushbackHost<'a> {
    pub w: &'a mut BattleWorld,
    pub me: EntityRef,
}

impl PushbackQueries for PushbackHost<'_> {
    fn ignores_pushback(&self) -> bool {
        self.w.ch(self.me).entity.data.ignore_pushback
    }

    fn buff_refuses_pushback(&self) -> bool {
        self.w.ch(self.me).entity.buffs.ignores_push_back()
    }

    fn hidden(&self) -> bool {
        super::hidden(self.w, self.me)
    }

    fn dash_windup_ms(&self) -> i32 {
        let c = self.w.ch(self.me);
        if c.entity.base.is_active(TARGETING_SLOT) {
            c.entity.targeting.dash_windup_ms
        } else {
            0
        }
    }

    fn resume_dash_windup(&mut self) {
        super::resume(self.w, self.me);
        if self.w.ch(self.me).entity.base.is_active(TARGETING_SLOT) {
            super::dash_reset(self.w, self.me);
        }
    }
}

/// The unit's `movementRequests` host; `component` is the visit's
/// movement component, out of its slot (see `MovementRequests`).
pub struct MovementRequestsHost {
    pub me: EntityRef,
}

impl MovementRequests<BattleWorld> for MovementRequestsHost {
    fn request_state(&mut self, w: &mut BattleWorld, component: &mut MovementState, state: i32) {
        let from = w.ch(self.me).entity.view.state;
        set_state_held(w, self.me, Some(component), None, state);
        let to = w.ch(self.me).entity.view.state;
        let id = w.base_id(self.me);
        w.events.movement_state_requested(w.tick, id, from, to);
    }

    fn charge_completed(&mut self, w: &mut BattleWorld, component: &mut MovementState) {
        let id = w.base_id(self.me);
        w.events.charge_completed(w.tick, id, component.charge_progress);
        with_movement_in_slot(w, self.me, component, |w| super::run_charge_action(w, self.me));
    }

    fn dash_landed(&mut self, w: &mut BattleWorld, component: &mut MovementState) {
        with_movement_in_slot(w, self.me, component, |w| super::land_dash(w, self.me));
    }
}

/// `t` is the unit's targeting state (the visit's, when one holds it out of the slot).
pub fn dasher_in_dash_range(
    w: &BattleWorld,
    me: EntityRef,
    t: &TargetingState,
    reference: EntityRef,
) -> bool {
    let e = &w.ch(me).entity;
    let data = &e.data;
    if e.buffs.pulls() {
        return false;
    }
    if t.dash_windup_ms > 0 {
        return true;
    }
    if speed_budget::speed_modifier(&e.buffs.speed_percents(), data.speed) < 1 {
        return false;
    }
    range_test::range_test(
        reference,
        e.view.x,
        e.view.y,
        data.dash_max_range,
        data.collision_radius + data.dash_min_range,
        false,
        w,
    )
}

/// `movement`/`targeting` are the components a visit holds out of the slot (None: in the slot).
pub fn dasher_start_dash(
    w: &mut BattleWorld,
    me: EntityRef,
    movement: Option<&mut MovementState>,
    targeting: Option<&mut TargetingState>,
    x: i32,
    y: i32,
    radius: i32,
) {
    let (from_x, from_y) = {
        let v = &w.ch(me).entity.view;
        (v.x, v.y)
    };
    let reference = match &targeting {
        Some(t) => t.reference,
        None => w.ch(me).entity.targeting.reference,
    };
    dash_start(w, me, movement, targeting, x, y, radius, 1);
    let id = w.base_id(me);
    let reference_id = w.base_id(reference.expect("a dash starts at the unit's reference"));
    w.events.dash_started(w.tick, id, Some(reference_id), from_x, from_y, x, y);
}

/// `movement`/`targeting` are the components a visit holds out of the slot (None: in the slot).
#[allow(clippy::too_many_arguments)]
pub fn dash_start(
    w: &mut BattleWorld,
    me: EntityRef,
    movement: Option<&mut MovementState>,
    targeting: Option<&mut TargetingState>,
    x: i32,
    y: i32,
    radius: i32,
    stops_in_range: i32,
) {
    let movement_active = w.ch(me).entity.base.is_active(MOVEMENT_SLOT);
    let config = unit_ref(w, me).movement_config.clone();
    let (width, height) = (w.grid.width, w.grid.height);
    let dashing = w.ch(me).entity.view.flag_bits.dashing();
    let dashing_before = w.ch(me).entity.view.pending_flags & dashing;
    // DashStart's setter call is its second-last step and needs the movement `start` borrows:
    // record it, undo start's flag, then apply the change and the flag, in that order.
    let mut requested = None;
    let mut record = |_: &mut BattleWorld, _: EntityRef, state: i32| requested = Some(state);
    let mut movement = movement;
    let take = movement.is_none() && movement_active;
    let mut own = MovementState::new();
    if take {
        swap_with_slot(w, me, Some(&mut own), None, None);
    }
    {
        let dash_movement = match movement.as_deref_mut() {
            Some(m) if movement_active => Some(m),
            Some(_) => None,
            None if take => Some(&mut own),
            None => None,
        };
        dash_start::start(w, me, dash_movement, &config, x, y, radius, stops_in_range, width, height, &mut record);
    }
    if take {
        swap_with_slot(w, me, Some(&mut own), None, None);
    }
    if let Some(state) = requested {
        let v = &mut w.ch_mut(me).entity.view;
        v.pending_flags = (v.pending_flags & !dashing) | dashing_before;
        set_state_held(w, me, movement, targeting, state);
        let v = &mut w.ch_mut(me).entity.view;
        v.pending_flags |= v.flag_bits.dashing();
    }
}
