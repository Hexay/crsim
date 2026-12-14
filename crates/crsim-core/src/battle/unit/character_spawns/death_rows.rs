//! The death spawn's rows and the id lists a child inherits.

use std::sync::Arc;

use super::riders::ring_turn;
use super::{clone_spawn, inset, next_spawn, spawned_row, standing};
use crate::battle::data::client_17_456;
use crate::battle::entity_holder;
use crate::battle::spawn::spawn_placement;
use crate::battle::unit::battle_world::{BattleWorld, DEATH_SPAWN_IMMUNE_FIRST_TICK, Slot};
use crate::battle::unit::character_entity;
use crate::battle::unit::unit_data::UnitData;
use crate::pathfinding::combat::packed_level;
use crate::pathfinding::grid::lane_assignment;
use crate::pathfinding::grid::tile_map::CELL_UNITS;
use crate::pathfinding::grid_entities::EntityRef;

pub fn death_spawn(w: &mut BattleWorld, dying: EntityRef, data: &Arc<UnitData>) {
    let Some(first) = data.death_spawn_character.as_deref() else {
        return;
    };
    let count = data.death_spawn_count;
    let Some(second_row) = data.death_spawn_character2.as_deref() else {
        death_spawn_row(w, dying, data, first, count, count == 1, -1, 0);
        return;
    };
    let total = count + data.death_spawn_count2;
    if total < 1 {
        crate::refuse!(
            "{}'s two death spawn rows count no child in all, which is not modelled",
            w.we(dying).name()
        );
    }
    let shift = data.spawn_angle_shift;
    let second = shift + ((180 + 360 / total / 2) & 0xffff);
    death_spawn_row(w, dying, data, first, count, count == 1, total, shift);
    death_spawn_row(w, dying, data, second_row, data.death_spawn_count2, false, total, second);
}

#[allow(clippy::too_many_arguments)]
pub fn death_spawn_row(
    w: &mut BattleWorld,
    dying: EntityRef,
    data: &Arc<UnitData>,
    row: &str,
    count: i32,
    no_offset: bool,
    total: i32,
    angle_base: i32,
) {
    let radius = data.death_spawn_radius;
    let child = spawned_row(w, row);
    // 17.456: SpawnRequest_place adds the child deferred, so admission runs its starting action.
    let admits_start = w.records.as_ref().is_some_and(|r| client_17_456::plays(r.tables().version()));
    if (child.building && child.hitpoints > 0)
        || child.spawn_pathfind_speed != 0
        || child.on_starting_action.is_some() && !admits_start
    {
        crate::refuse!(
            "{}'s death spawn {} replaces it, paths to its point or starts an action, which is not modelled",
            w.we(dying).name(),
            child.name
        );
    }
    if data.death_spawn_min_radius != 0 && data.death_spawn_min_radius != radius {
        crate::refuse!(
            "{}'s death spawn draws its ring radius, which is not modelled",
            w.we(dying).name()
        );
    }
    if data.death_spawn_deploy_time_ms < 0 {
        crate::refuse!(
            "{}'s death spawn has a negative deploy time, which is not modelled",
            w.we(dying).name()
        );
    }
    let from_x = w.we(dying).view.x;
    let from_y = w.we(dying).view.y;
    for i in 0..count {
        let mut at;
        if radius != 0 {
            at = if total == -1 {
                spawn_placement::position_turn(
                    from_x,
                    from_y,
                    i,
                    count,
                    false,
                    radius,
                    ring_turn(w, dying),
                    spawn_placement::NO_REACH,
                    0,
                    0,
                    &|_: i32, _: i32| true,
                )
            } else {
                spawn_placement::ring(from_x, from_y, i, count, total, angle_base, radius)
            };
            if data.spawn_const_priority {
                let lane = lane_assignment::lane(w.tile_map, from_x, from_y, -1, 0);
                let tick = w.tick;
                let dying_id = w.base_id(dying);
                w.events.ring_lane_asked(tick, dying_id, from_x, from_y, lane);
                at = spawn_placement::mirrored(&at, from_x, from_y, lane, w.we(dying).side() & 1);
            }
        } else {
            at = spawn_placement::position_reach(
                from_x,
                from_y,
                i,
                count,
                no_offset,
                0,
                w.we(dying).data.collision_radius + child.collision_radius,
                w.we(dying).side() & 1,
                w.tile_map.width() * CELL_UNITS,
                &standing(w, child.collision_radius),
            );
            if count == 1 && child.hitpoints <= 0 && child.range != 0 {
                crate::refuse!(
                    "{}'s death spawn is an object without hit points with a range, which is not modelled",
                    w.we(dying).name()
                );
            }
        }
        let x = inset(at[0], w.tile_map.width());
        let y = inset(at[1], w.tile_map.height());
        let name = w.we(dying).name().to_owned();
        let made = next_spawn(w, &name);
        let side = w.we(dying).side();
        let level = packed_level::level(packed_level::pack(w.we(dying).packed_level, &child.rarity));
        let spawned =
            character_entity::spawned(w, child.clone(), format!("{name}_{made}"), side, x, y, level);
        if radius != 0 && data.death_spawn_pushback {
            w.ch_mut(spawned).fly_back_from(from_x, from_y);
        }
        if data.spawn_const_priority {
            w.we_mut(spawned).view.squared_distance_reduction = (i * 80) * (i * 80);
        }
        if child.hitpoints <= 0 && child.deploy_time_ms >= 1 {
            character_entity::start_deploying(w, spawned);
        }
        if data.death_spawn_deploy_time_ms > 0 {
            character_entity::deploy_for(w, spawned, data.death_spawn_deploy_time_ms);
            let (dir_x, dir_y) = (w.we(dying).view.dir_x, w.we(dying).view.dir_y);
            w.we_mut(spawned).view.dir_x = dir_x;
            w.we_mut(spawned).view.dir_y = dir_y;
        }
        clone_spawn(w, dying, spawned);
        let made_x = w.we(spawned).view.x;
        let made_y = w.we(spawned).view.y;
        if admits_start {
            w.ch_mut(spawned).set_start_on_admission();
        }
        entity_holder::add_registered(w, spawned);
        if data.death_inherit_ignore_list && w.as_ch(dying).is_some() {
            inherit_id_lists(w, dying, spawned);
        }
        if DEATH_SPAWN_IMMUNE_FIRST_TICK {
            w.ch_mut(spawned).start_spawn_immunity();
        }
        let tick = w.tick;
        let (source_id, child_id) = (w.base_id(dying), w.base_id(spawned));
        w.events.character_spawned(tick, source_id, child_id, made_x, made_y);
    }
}

pub fn inherit_id_lists(w: &mut BattleWorld, dying: EntityRef, child: EntityRef) {
    let held = w.base_id(dying);
    let added = w.base_id(child);
    for entity in w.holder.entities().to_vec() {
        if entity == child {
            continue;
        }
        if let Slot::Projectile(projectile) = w.slot_mut(entity) {
            if projectile.hit_ids.contains(&held) {
                projectile.hit_ids.push(added);
            }
        } else if matches!(w.slot(entity), Slot::AreaEffect(a) if a.struck_list_holds(held)) {
            crate::refuse!(
                "{} would join the id list of {} in place of {}, which is not modelled",
                w.we(child).name(),
                crate::battle::spawn::spawn_host::name(w, entity),
                w.we(dying).name()
            );
        }
    }
}
