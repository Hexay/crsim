//! Lane switch, dashes and the friend-collecting host
//! (`friendCollecting()` returns the anonymous host: its methods are the `friend_*` fns).

use std::sync::Arc;

use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::action_owner::name_of;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::projectile::projectile_data::ProjectileData;
use crate::battle::target_locks::TargetLocks;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid::relocation;
use crate::pathfinding::grid::tile_map::CELL_UNITS;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state;
use crate::pathfinding::math::fixed_math;
use crate::pathfinding::target::reference_validator;

use super::{
    GOLDEN_KNIGHT_ONLY_DASH_FORWARD, LOGIC_CHAIN_DASH_STOP_AT_TOWER, MOVEMENT_SLOT, dash_start,
    selection_validate, set_reference_plain, set_state, switch_component, unit_mut,
};
use crate::battle::unit::world_entity::build_action;

pub fn switch_lanes(w: &mut BattleWorld, me: EntityRef) {
    let (view_x, y) = {
        let view = &w.ch(me).entity.view;
        (view.x, view.y)
    };
    let x = w.grid.width * CELL_UNITS - view_x;
    let grid = &w.grid;
    let packed = relocation::relocate(grid.width, grid.height, x, y, -1, |c, r| grid.water(c, r));
    let to_x = relocation::unpack_x(packed);
    let to_y = relocation::unpack_y(packed);
    switch_component(w, me, MOVEMENT_SLOT, true);
    let unit = unit_mut(w, me);
    unit.movement.explicit_x = to_x;
    unit.movement.explicit_y = to_y;
    let reference = w.ch(me).entity.targeting.reference;
    set_state(w, me, grid_entity_state::INGAME_PATHFIND);
    let tick = w.tick();
    let id = w.base_id(me);
    let reference = reference.map(|r| w.base_id(r));
    w.events.lanes_switched(tick, id, x, y, to_x, to_y, reference);
}

fn neighbours(w: &BattleWorld, x: i32, y: i32, radius: i32) -> Vec<EntityRef> {
    let mut found = Vec::new();
    let reach = i64::from(radius) * i64::from(radius);
    for &entity in w.holder.entities() {
        if let Some(other) = w.as_we(entity) {
            let dx = (i64::from(other.view.x) - i64::from(x)).wrapping_abs();
            let dy = (i64::from(other.view.y) - i64::from(y)).wrapping_abs();
            if dx <= i64::from(radius) && dy <= i64::from(radius) && dx * dx + dy * dy <= reach {
                found.push(entity);
            }
        }
    }
    found
}

pub fn dash_onto(w: &mut BattleWorld, me: EntityRef, target: EntityRef) {
    switch_component(w, me, MOVEMENT_SLOT, true);
    dash_reset(w, me);
    set_reference_plain(w, me, Some(target));
    let view = &w.we(target).view;
    let (x, y, radius) = (view.x, view.y, view.collision_radius);
    chained_dash_start(w, me, x, y, radius);
}

fn chained_dash_start(w: &mut BattleWorld, me: EntityRef, x: i32, y: i32, radius: i32) {
    let (from_x, from_y) = {
        let view = &w.ch(me).entity.view;
        if (view.flags & view.flag_bits.no_dash()) != 0 {
            return;
        }
        (view.x, view.y)
    };
    let reference = w.ch(me).entity.targeting.reference;
    if w.ch(me).entity.data.dash_count >= 1 {
        let reference_id = w.we(reference.expect("a dash's reference")).view.id;
        let t = &mut w.ch_mut(me).entity.targeting;
        t.dash_chain_count += 1;
        t.hit_target_ids.push(reference_id);
        if (t.dash_first_x | t.dash_first_y) == 0 {
            t.dash_first_x = x - from_x;
            t.dash_first_y = y - from_y;
        }
    }
    dash_start(w, me, None, None, x, y, radius, 1);
    let tick = w.tick();
    let id = w.base_id(me);
    let reference_id = w.base_id(reference.expect("a dash's reference"));
    w.events.dash_started(tick, id, Some(reference_id), from_x, from_y, x, y);
    w.events.chain_dash_started(tick, id, from_x, from_y, x, y, radius);
}

pub fn dash_reset(w: &mut BattleWorld, me: EntityRef) {
    let dash_count = w.ch(me).entity.data.dash_count;
    let t = &mut w.ch_mut(me).entity.targeting;
    t.dash_chain_count = 0;
    t.dash_first_x = 0;
    t.dash_first_y = 0;
    if dash_count >= 1 {
        t.hit_target_ids.clear();
        set_reference_plain(w, me, None);
    }
}

pub fn chain_dash(w: &mut BattleWorld, me: EntityRef, new_state: i32) -> bool {
    if new_state != grid_entity_state::MOVING {
        return false;
    }
    let data = Arc::clone(&w.ch(me).entity.data);
    let (count, reference, first_x, first_y) = {
        let t = &w.ch(me).entity.targeting;
        (t.dash_chain_count, t.reference, t.dash_first_x, t.dash_first_y)
    };
    let tick = w.tick();
    let id = w.base_id(me);
    if count < 1 || count >= data.dash_count {
        let reference = reference.map(|r| w.base_id(r));
        w.events.chain_dash_ended(tick, id, count, reference);
        return false;
    }
    let (x, y, side) = {
        let view = &w.ch(me).entity.view;
        (view.x, view.y, view.side)
    };
    let radius = if data.dash_secondary_range > 0 { data.dash_secondary_range } else { data.dash_max_range };
    let back_squared = data.back_dash_radius * data.back_dash_radius;
    let mut best: Option<EntityRef> = None;
    let mut best_squared = i32::MAX;
    for other in neighbours(w, x, y, radius) {
        if Some(other) == reference {
            continue;
        }
        if !selection_validate(w, me, Some(other), reference_validator::MODE_TAKE) {
            continue;
        }
        let (ox, oy) = {
            let view = &w.we(other).view;
            (view.x, view.y)
        };
        let squared = fixed_math::squared_distance(x, y, ox, oy);
        if squared > best_squared {
            continue;
        }
        if squared > back_squared {
            let dy = oy - y;
            if !GOLDEN_KNIGHT_ONLY_DASH_FORWARD {
                let dx = ox - x;
                if dx * first_x + first_y * dy < 0 {
                    continue;
                }
            } else if (first_x | first_y) != 0 {
                let sign = if (side & 1) == 0 { 1 } else { -1 };
                if sign * dy < 0 {
                    continue;
                }
            }
        }
        best = Some(other);
        best_squared = squared;
    }
    let Some(best) = best.filter(|_| {
        !(reference.is_some_and(|r| w.we(r).view.crown_tower) && LOGIC_CHAIN_DASH_STOP_AT_TOWER)
    }) else {
        let reference = reference.map(|r| w.base_id(r));
        w.events.chain_dash_ended(tick, id, count, reference);
        return false;
    };
    let best_id = w.base_id(best);
    w.events.chain_dashed(tick, id, best_id, count, x, y);
    set_reference_plain(w, me, Some(best));
    let (bx, by) = {
        let view = &w.we(best).view;
        (view.x, view.y)
    };
    chained_dash_start(w, me, bx, by, 0);
    true
}

pub fn friend_owner_id(w: &BattleWorld, me: EntityRef) -> i32 {
    w.base_id(me)
}

pub fn friend_query(w: &mut BattleWorld, me: EntityRef, radius: i32, filter: &GameObjectFilter) -> Vec<i32> {
    let mut ids = Vec::new();
    for entity in w.object_query(me, radius, filter) {
        ids.push(w.base_id(entity));
    }
    ids
}

pub fn friend_found(w: &BattleWorld, _me: EntityRef, id: i32) -> bool {
    w.live_object(id).is_some_and(|e| w.as_ch(e).is_some())
}

pub fn friend_squared_distance(w: &BattleWorld, me: EntityRef, id: i32) -> i32 {
    let other = &w.we(w.live_object(id).expect("a live friend")).view;
    let view = &w.ch(me).entity.view;
    fixed_math::squared_distance(view.x, view.y, other.x, other.y)
}

pub fn friend_no_attack(w: &BattleWorld, me: EntityRef) -> bool {
    let view = &w.ch(me).entity.view;
    (view.flags & view.flag_bits.no_attack()) != 0
}

pub fn friend_hit_speed(w: &BattleWorld, me: EntityRef, step_ms: i32) -> i32 {
    w.ch(me).entity.buffs.hit_speed(step_ms)
}

pub fn friend_locks(w: &mut BattleWorld, _me: EntityRef) -> &mut TargetLocks {
    w.locks()
}

pub fn friend_request_ability(w: &mut BattleWorld, me: EntityRef) {
    super::request_ability(w, me);
}

pub fn friend_schedule(w: &mut BattleWorld, me: EntityRef, target_id: i32, action: ActionRef) {
    let target = w.live_object(target_id).expect("a live friend");
    let name = name_of(w, action);
    let built = build_action(w, target, &name);
    action_holder::holder_mut(w, target);
    action_holder::holder_mut(w, me);
    action_holder::schedule_caused(w, target, built, OWN_DELAY, false, Some(me));
}

pub fn friend_launch(w: &mut BattleWorld, me: EntityRef, projectile: &Arc<ProjectileData>, friend_id: i32) {
    let friend = w.live_object(friend_id).expect("a live friend");
    w.launch_at(me, projectile, friend);
}
