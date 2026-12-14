//! The guard host (`guardHost()` returns the anonymous
//! host: its methods are the `guard_*` fns).

use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_entity::{self as ce, MOVEMENT_SLOT};
use crate::pathfinding::grid::tile_map;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state;
use crate::pathfinding::r#move::dash_start;
use crate::pathfinding::r#move::movement_state::MovementState;

pub fn guard_state(w: &BattleWorld, me: EntityRef) -> i32 {
    w.ch(me).entity.view.state
}

pub fn guard_deploy_countdown_ms(w: &BattleWorld, me: EntityRef) -> i32 {
    w.ch(me).entity.view.deploy_countdown
}

pub fn guard_cut_deploy(w: &mut BattleWorld, me: EntityRef) {
    w.ch_mut(me).entity.view.deploy_countdown = 0;
    ce::set_state(w, me, grid_entity_state::STANDING);
}

pub fn guard_team_sign(w: &BattleWorld, me: EntityRef) -> i32 {
    if (w.ch(me).entity.side() & 1) == 0 { 1 } else { -1 }
}

/// The area's id.
pub fn guard_spawn_area(w: &mut BattleWorld, me: EntityRef, action: &str, row: &str, phase: i32) -> i32 {
    let area = w.spawn_area_effect(me, action, row, me, 0, 0, phase, false);
    w.base_id(area)
}

pub fn guard_end_area(w: &mut BattleWorld, _me: EntityRef, id: i32) {
    if let Some(entity) = w.live_or_queued(id)
        && let Some(area) = w.as_aoe_mut(entity)
    {
        area.end();
    }
}

pub fn guard_has_targeting(_w: &BattleWorld, _me: EntityRef) -> bool {
    true
}

pub fn guard_clamp(w: &BattleWorld, _me: EntityRef, x: i32, y: i32) -> [i32; 2] {
    let top = w.grid.width * tile_map::CELL_UNITS - 1;
    let bottom = w.grid.height * tile_map::CELL_UNITS - 1;
    [if x > 0 { x.min(top) } else { 0 }, if y > 0 { y.min(bottom) } else { 0 }]
}

/// Gotcha: the setter call is recorded and applied after `DashStart.start` as in grid_hosts'
/// `dasher_start_dash` (its pending DASHING flag undone and set again after the change).
pub fn guard_charge(w: &mut BattleWorld, me: EntityRef, x: i32, y: i32) {
    let (from_x, from_y) = (w.ch(me).entity.view.x, w.ch(me).entity.view.y);
    let reference = w.ch(me).entity.targeting.reference;
    let movement_active = w.ch(me).entity.base.is_active(MOVEMENT_SLOT);
    let config = ce::unit_ref(w, me).movement_config.clone();
    let (width, height) = (w.grid.width, w.grid.height);
    let dashing = w.ch(me).entity.view.flag_bits.dashing();
    let dashing_before = w.ch(me).entity.view.pending_flags & dashing;
    let mut requested = None;
    let mut record = |_: &mut BattleWorld, _: EntityRef, state: i32| requested = Some(state);
    let mut m = MovementState::new();
    ce::swap_with_slot(w, me, Some(&mut m), None, None);
    let movement = if movement_active { Some(&mut m) } else { None };
    dash_start::start(w, me, movement, &config, x, y, 0, 0, width, height, &mut record);
    ce::swap_with_slot(w, me, Some(&mut m), None, None);
    if let Some(state) = requested {
        let v = &mut w.ch_mut(me).entity.view;
        v.pending_flags = (v.pending_flags & !dashing) | dashing_before;
        ce::set_state(w, me, state);
        let v = &mut w.ch_mut(me).entity.view;
        v.pending_flags |= v.flag_bits.dashing();
    }
    let (id, reference_id) = (w.base_id(me), reference.map(|r| w.base_id(r)));
    w.events.dash_started(w.tick, id, reference_id, from_x, from_y, x, y);
}

pub fn guard_stepped(w: &mut BattleWorld, me: EntityRef, charging: bool, tags: i64, done: bool, calls: &[String]) {
    let id = w.base_id(me);
    w.events.guard_stepped(w.tick, id, charging, tags, done, calls);
}
