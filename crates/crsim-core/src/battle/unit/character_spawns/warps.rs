//! Spawn guards, warps and the building gap.

use super::{BESIDE_BUILDING_GAP, BESIDE_BUILDING_SEARCH, WARP_BLOCKED_CELL, WARP_SEARCH_ROWS};
use super::{inset, next_spawn, spawned_row};
use crate::battle::action::action_holder;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::battle_action::Action;
use crate::battle::action::warp_character::WarpCharacterColumns;
use crate::battle::entity_holder;
use crate::battle::projectile::projectile_entity;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::battle::unit::{character_entity, world_entity};
use crate::pathfinding::combat::packed_level;
use crate::pathfinding::grid::relocation;
use crate::pathfinding::grid::tile_map::{CELL_UNITS, WATER_BIT};
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::math::fixed_math;

pub fn spawn_guard(w: &mut BattleWorld, area_effect: EntityRef, action: ActionRef, phase: i32) {
    let tree = w.tree(action.tree);
    let Action::SpawnGuard(guard_action) = tree.get(action.id) else {
        panic!("a SpawnGuard action")
    };
    let columns = guard_action.columns.clone();
    let action_name = guard_action.row.name.clone();
    let row = spawned_row(w, &columns.spawn_data);
    w.aoe(area_effect).refuse_clones_spawn(&format!("spawns {}", row.name));
    if row.on_starting_action.is_some() {
        crate::refuse!("{} makes {}, which starts an action, not modelled", action_name, row.name);
    }
    let x = w.aoe(area_effect).x;
    let y = w.aoe(area_effect).y;
    let sign = if (w.aoe(area_effect).side & 1) == 0 { 1 } else { -1 };
    let behind = y - columns.appear_behind_at_distance * sign;
    let grid = &w.grid;
    let packed = relocation::relocate(grid.width, grid.height, x, behind, -1, |c, r| grid.water(c, r));
    let gx = relocation::unpack_x(packed);
    let gy = relocation::unpack_y(packed);
    let name = crate::battle::spawn::spawn_host::name(w, area_effect);
    let made = next_spawn(w, &name);
    let side = w.aoe(area_effect).side;
    let level = packed_level::level(packed_level::pack(w.aoe(area_effect).packed_level, &row.rarity));
    let (sx, sy) = (inset(gx, w.tile_map.width()), inset(gy, w.tile_map.height()));
    let guard = character_entity::spawned(w, row.clone(), format!("{name}_{made}"), side, sx, sy, level);
    let holder = world_entity::action_holder(w, guard);
    let run = guard_action.guard_run(w, action, guard, x, y);
    action_holder::list(w, holder, run);
    entity_holder::add_registered(w, guard);
    let tick = w.tick;
    let guard_id = w.base_id(guard);
    w.events.guard_registered(tick, guard_id);
    w.ch_mut(guard).face_toward(x, y);
    character_entity::deploy_after_registration(w, guard);
    let tick = w.tick;
    let area_id = w.base_id(area_effect);
    w.events.guard_started(tick, area_id, &action_name, phase, guard_id, x, behind, gx, gy);
}

pub fn warp(w: &mut BattleWorld, unit: EntityRef, action: ActionRef, phase: i32) {
    let tree = w.tree(action.tree);
    let Action::WarpCharacter(warp_action) = tree.get(action.id) else {
        panic!("a WarpCharacter action")
    };
    let columns = &warp_action.columns;
    let start_x = w.we(unit).view.x;
    let start_y = w.we(unit).view.y;
    // Gotcha: 2v2 side 2 warps as team 0; a raw `side == 0` test would send it forward.
    let side = w.we(unit).side();
    let side = if (2..=3).contains(&side) { side & 1 } else { side };
    let sign = if side == 0 { 1 } else { -1 };
    let mut x = columns.warp_x * sign + start_x;
    let mut y = columns.warp_y * sign + start_y;
    let max_x = w.grid.width * CELL_UNITS - 1;
    let max_y = w.grid.height * CELL_UNITS - 1;
    x = if x > 0 { x.min(max_x) } else { 0 };
    y = if y > 0 { y.min(max_y) } else { 0 };
    if columns.avoid_water || columns.avoid_blocked {
        let col = x / CELL_UNITS;
        let row = y / CELL_UNITS;
        if !warp_landing_allowed(w, columns, col, row) {
            let first = if y - row * CELL_UNITS >= CELL_UNITS / 2 { 1 } else { -1 };
            let mut found = row;
            for k in 1..=WARP_SEARCH_ROWS {
                if warp_landing_allowed(w, columns, col, row + first * k) {
                    found = row + first * k;
                    break;
                }
                if warp_landing_allowed(w, columns, col, row - first * k) {
                    found = row - first * k;
                    break;
                }
            }
            y = found * CELL_UNITS + CELL_UNITS / 2;
        }
    }
    let reference_before = w.we(unit).targeting.reference;
    w.ch_mut(unit).warp_to(x, y);
    if columns.reset_pending_damage {
        reset_pending_damage_at_warp(w, unit, &warp_action.row.name);
    }
    if columns.reset_path {
        w.ch_mut(unit).reset_route();
    }
    if columns.reset_target {
        w.ch_mut(unit).reset_target_after_warp();
    }
    let before = reference_before.map(|r| w.we(r).view.name.clone());
    let tick = w.tick;
    let unit_id = w.base_id(unit);
    let name = &warp_action.row.name;
    w.events.warped(tick, unit_id, name, phase, start_x, start_y, before.as_deref());
}

pub fn reset_pending_damage_at_warp(w: &mut BattleWorld, unit: EntityRef, action: &str) {
    for entity in w.holder.entities().to_vec() {
        let aimed = match w.slot(entity) {
            Slot::Projectile(p) => p.target == Some(unit) && !p.data.allow_reset_target,
            _ => false,
        };
        if aimed && projectile_entity::registered_pending_amount(w, entity) != 0 {
            crate::refuse!(
                "{} warps {} with {} aimed at it, whose row keeps its target through the reset with damage on its way, not modelled",
                action,
                w.we(unit).name(),
                w.proj(entity).name()
            );
        }
    }
    w.we_mut(unit).view.pending_damage_amount = 0;
    w.drop_projectiles_aimed_at(unit);
}

pub fn warp_landing_allowed(
    w: &BattleWorld,
    columns: &WarpCharacterColumns,
    col: i32,
    row: i32,
) -> bool {
    if row < 0 || col >= w.grid.width || row >= w.grid.height {
        return false;
    }
    if columns.avoid_water && (w.grid.tiles(col, row) & WATER_BIT) != 0 {
        return false;
    }
    !(columns.avoid_blocked && w.grid.tiles(col, row) == WARP_BLOCKED_CELL)
}

pub fn beside_another_building(w: &BattleWorld, self_: EntityRef) -> bool {
    let own = &w.we(self_).view;
    let x = own.x;
    let y = own.y;
    let mut nearest = None;
    let mut best = i32::MAX;
    for &entity in w.holder.entities() {
        let Some(other) = w.as_we(entity) else {
            continue;
        };
        if entity == self_ {
            continue;
        }
        let view = &other.view;
        if !view.building {
            continue;
        }
        // Squared in 32 bits as the search takes it; the reach is compared without a sign.
        let dx = x.wrapping_sub(view.x);
        let dy = y.wrapping_sub(view.y);
        let squared = dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy));
        if squared >= best {
            continue;
        }
        let reach = view.collision_radius + BESIDE_BUILDING_SEARCH;
        if (squared as u32) < (reach.wrapping_mul(reach) as u32) {
            best = squared;
            nearest = Some(view);
        }
    }
    let Some(nearest) = nearest else {
        return false;
    };
    let distance = fixed_math::guarded_distance(x - nearest.x, y - nearest.y);
    distance - own.collision_radius - nearest.collision_radius < BESIDE_BUILDING_GAP
}
