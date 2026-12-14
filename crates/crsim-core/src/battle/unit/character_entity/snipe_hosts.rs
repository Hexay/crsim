//! The MusketeerSnipe and GoblinHutLife hosts. Their
//! accessors (`snipeHost`, `goblinHutLife`) only return the anonymous host, whose methods are the
//! `snipe_*` and `goblin_hut_*` fns. Split: ghost_hosts.rs holds the ghost and Counter hosts.

use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::goblin_hut_life_state::GoblinHutLifeStateEvent as GoblinHutEvent;
use crate::battle::action::musketeer_snipe::MusketeerSnipe;
use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_spawns;
use crate::battle::unit::world_events::values::goblin_hut_event;
use crate::pathfinding::grid::relocation;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state;
use crate::pathfinding::math::fixed_math;
use crate::pathfinding::target::reference_validator;

use super::{
    SNIPE_HIT_STEP, TARGETING_SLOT, selection_validate, set_reference_plain,
};
use crate::battle::unit::battle_validator_queries::BattleValidatorQueries;
use crate::pathfinding::target::range_test;

pub fn snipe_targeting_on(w: &BattleWorld, me: EntityRef) -> bool {
    let c = w.ch(me);
    let state = c.entity.view.state;
    // The deploy, and the wait before it, keep the targeting component off.
    c.entity.base.is_active(TARGETING_SLOT)
        && state != grid_entity_state::DEPLOYING
        && state != grid_entity_state::WAITING_TO_DEPLOY
}

pub fn snipe_lock_target_tagged(w: &BattleWorld, me: EntityRef) -> bool {
    let view = &w.ch(me).entity.view;
    (view.flags & view.flag_bits.lock_target()) != 0
}

pub fn snipe_reference_locked_by_buff(w: &BattleWorld, me: EntityRef) -> bool {
    let t = &w.ch(me).entity.targeting;
    t.reference.is_some() && t.target_locking_buffs > 0
}

pub fn snipe_hits_stopped(w: &BattleWorld, me: EntityRef) -> bool {
    w.ch(me).entity.buffs.hit_speed(SNIPE_HIT_STEP) == 0
}

pub fn snipe_candidates(
    w: &mut BattleWorld,
    me: EntityRef,
    half_width: i32,
    half_length: i32,
    minimum_range: i32,
    filter: &GameObjectFilter,
) -> Vec<i32> {
    let (at_x, at_y, at_radius, side, name) = {
        let e = &w.ch(me).entity;
        (e.view.x, e.view.y, e.view.collision_radius, e.side(), e.data.name.clone())
    };
    let reach = i64::from(at_radius) + i64::from(minimum_range);
    let reach_squared = reach * reach;
    let mut kept: Vec<[i64; 2]> = Vec::new();
    for object in w.rectangle_query_side(side, &name, at_x, at_y, half_width, half_length, filter) {
        let view = &w.we(object).view;
        let dx = i64::from(view.x - at_x);
        let dy = i64::from(view.y - at_y);
        let radius = i64::from(view.collision_radius);
        let beyond = 0.max(dx * dx + dy * dy - radius * radius);
        if minimum_range >= 1 && reach_squared > beyond {
            continue;
        }
        kept.push([dx * dx + dy * dy, i64::from(w.base_id(object))]);
    }
    // Nearest first; the sort is stable, so objects at one distance keep the box's order.
    kept.sort_by_key(|candidate| candidate[0]);
    let mut ids = Vec::new();
    for candidate in &kept {
        ids.push(candidate[1] as i32);
    }
    ids
}

pub fn snipe_validates(w: &mut BattleWorld, me: EntityRef, id: i32, take_mode: bool) -> bool {
    let mode = if take_mode { reference_validator::MODE_TAKE } else { reference_validator::MODE_RECHECK };
    let object = snipe_object(w, id);
    selection_validate(w, me, Some(object), mode)
}

pub fn snipe_x_of(w: &BattleWorld, _me: EntityRef, id: i32) -> i32 {
    w.we(snipe_object(w, id)).view.x
}

pub fn snipe_radius_of(w: &BattleWorld, _me: EntityRef, id: i32) -> i32 {
    w.we(snipe_object(w, id)).view.collision_radius
}

pub fn snipe_x(w: &BattleWorld, me: EntityRef) -> i32 {
    w.ch(me).entity.view.x
}

pub fn snipe_radius(w: &BattleWorld, me: EntityRef) -> i32 {
    w.ch(me).entity.view.collision_radius
}

pub fn snipe_squared_distance(w: &BattleWorld, me: EntityRef, id: i32) -> i32 {
    let view = &w.we(snipe_object(w, id)).view;
    let own = &w.ch(me).entity.view;
    fixed_math::squared_distance(view.x, view.y, own.x, own.y)
}

/// The reference's id
pub fn snipe_reference(w: &BattleWorld, me: EntityRef) -> i32 {
    match w.ch(me).entity.targeting.reference {
        None => MusketeerSnipe::NONE,
        Some(reference) => w.we(reference).view.id,
    }
}

pub fn snipe_in_row_reach(w: &BattleWorld, me: EntityRef, id: i32) -> bool {
    let e = &w.ch(me).entity;
    let reach = e.data.range + e.data.collision_radius;
    range_test::range_test(snipe_object(w, id), e.view.x, e.view.y, reach, 0, false, w)
}

pub fn snipe_take(w: &mut BattleWorld, me: EntityRef, id: i32) {
    let object = snipe_object(w, id);
    set_reference_plain(w, me, Some(object));
}

pub fn snipe_drop_reference(w: &mut BattleWorld, me: EntityRef) {
    let t = &mut w.ch_mut(me).entity.targeting;
    t.reference = None;
    t.kept_by_pending_damage_check = false;
}

pub fn snipe_raise_lock_target(w: &mut BattleWorld, me: EntityRef) {
    w.ch_mut(me).entity.raise_lock_target();
}

fn snipe_object(w: &BattleWorld, id: i32) -> EntityRef {
    w.live_object(id).filter(|&e| w.as_we(e).is_some()).expect("a live world entity")
}

pub fn goblin_hut_owner_x(w: &BattleWorld, me: EntityRef) -> i32 {
    w.ch(me).entity.view.x
}

pub fn goblin_hut_owner_y(w: &BattleWorld, me: EntityRef) -> i32 {
    w.ch(me).entity.view.y
}

pub fn goblin_hut_reach(w: &BattleWorld, me: EntityRef) -> i32 {
    let data = &w.ch(me).entity.data;
    data.collision_radius + data.range
}

pub fn goblin_hut_query(w: &mut BattleWorld, me: EntityRef, radius: i32, filter: &GameObjectFilter) -> Vec<i32> {
    let mut ids = Vec::new();
    for entity in w.shape_query(me, radius, filter) {
        ids.push(w.base_id(entity));
    }
    ids
}

pub fn goblin_hut_live(w: &BattleWorld, _me: EntityRef, id: i32) -> bool {
    w.live_object(id).is_some_and(|e| w.as_we(e).is_some())
}

pub fn goblin_hut_x(w: &BattleWorld, _me: EntityRef, id: i32) -> i32 {
    w.we(goblin_hut_object(w, id)).view.x
}

pub fn goblin_hut_y(w: &BattleWorld, _me: EntityRef, id: i32) -> i32 {
    w.we(goblin_hut_object(w, id)).view.y
}

pub fn goblin_hut_radius(w: &BattleWorld, _me: EntityRef, id: i32) -> i32 {
    w.we(goblin_hut_object(w, id)).view.collision_radius
}

pub fn goblin_hut_valid(w: &BattleWorld, me: EntityRef, id: i32) -> bool {
    let only_buildings = w.ch(me).entity.data.target_only_buildings;
    let t = &w.ch(me).entity.targeting;
    let object = Some(goblin_hut_object(w, id));
    let queries = BattleValidatorQueries { w };
    reference_validator::shared_validate(t, object, false, only_buildings, false, false, w, &queries)
}

pub fn goblin_hut_active(w: &BattleWorld, me: EntityRef) -> bool {
    w.ch(me).entity.base.is_active(TARGETING_SLOT)
}

pub fn goblin_hut_spawn_speed(w: &BattleWorld, me: EntityRef, step_ms: i32) -> i32 {
    w.ch(me).entity.buffs.spawn_speed(step_ms)
}

pub fn goblin_hut_schedule(w: &mut BattleWorld, me: EntityRef, action: ActionRef) {
    action_holder::holder_mut(w, me);
    action_holder::schedule_caused(w, me, action, OWN_DELAY, false, Some(me));
}

pub fn goblin_hut_arena_width(w: &BattleWorld, _me: EntityRef) -> i32 {
    w.grid.width
}

pub fn goblin_hut_arena_height(w: &BattleWorld, _me: EntityRef) -> i32 {
    w.grid.height
}

/// `{x, y}`
pub fn goblin_hut_relocated(w: &BattleWorld, _me: EntityRef, x: i32, y: i32) -> [i32; 2] {
    let grid = &w.grid;
    let packed = relocation::relocate(grid.width, grid.height, x, y, -1, |c, r| grid.water(c, r));
    [relocation::unpack_x(packed), relocation::unpack_y(packed)]
}

pub fn goblin_hut_spawn(w: &mut BattleWorld, me: EntityRef, row: &str, x: i32, y: i32) {
    character_spawns::spawn_one(w, me, row, x, y);
}

pub fn goblin_hut_log(w: &mut BattleWorld, me: EntityRef, event: &GoblinHutEvent) {
    let tick = w.tick();
    let id = w.base_id(me);
    w.events.goblin_hut_logged(tick, id, goblin_hut_event(event));
}

fn goblin_hut_object(w: &BattleWorld, id: i32) -> EntityRef {
    w.live_object(id).filter(|&e| w.as_we(e).is_some()).expect("a live world entity")
}
