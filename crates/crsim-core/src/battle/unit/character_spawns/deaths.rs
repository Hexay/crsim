//! Impact spawns and the death spawns of a dying object's buffs.

use super::{clone_spawn, inset, next_spawn, spawned_row, standing};
use crate::battle::data::client_17_456;
use crate::battle::deploy::formation;
use crate::battle::entity_holder;
use crate::battle::spawn::spawn_placement;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_entity;
use crate::battle::unit::standard1v1_battle::LANE_BASED_DEPLOY_SEQUENCE;
use crate::battle::unit::world_events::values;
use crate::pathfinding::combat::packed_level;
use crate::pathfinding::grid::lane_assignment;
use crate::pathfinding::grid::relocation;
use crate::pathfinding::grid::tile_map::CELL_UNITS;
use crate::pathfinding::grid_entities::EntityRef;

pub fn impact_spawn(w: &mut BattleWorld, projectile: EntityRef, x: i32, y: i32) {
    let data = w.proj(projectile).data.clone();
    let row = if w.proj(projectile).deflections >= 1 && data.deflected_character_spawn.is_some() {
        data.deflected_character_spawn.clone()
    } else {
        data.spawn_character.clone()
    };
    let child = spawned_row(w, row.as_deref().expect("a spawn character"));
    // libg 0x12b787c makes a building through the same FUN_01003b44 path as a character (BabyDragon_crazy_1_Egg).
    let building_ok = child.building && client_17_456::plays(w.records().tables().version());
    if child.hitpoints <= 0 || (child.building && !building_ok) || child.spawn_pathfind_speed != 0 {
        crate::refuse!(
            "{}'s impact makes {}, without hit points, a building or pathing to its point, which is not modelled",
            data.name,
            child.name
        );
    }
    let count = data.spawn_character_count;
    let width = w.tile_map.width();
    let height = w.tile_map.height();
    let lane = lane_assignment::lane(w.tile_map, x, y, -1, 0);
    for i in 0..count {
        let offset = formation::offset(
            i,
            count,
            if count == 1 { 0 } else { child.collision_radius },
            0,
            if (w.proj(projectile).side & 1) == 0 { 1 } else { 0 },
            lane,
            child.spawn_angle_shift,
            0,
            true,
            LANE_BASED_DEPLOY_SEQUENCE,
        );
        let cx = inset(x + offset[0], width);
        let cy = inset(y + offset[1], height);
        // The child's lane is asked with the impact's x as the reference and no flag: a child made
        // across the centre column from the impact is swapped to the impact's side.
        let child_lane = lane_assignment::lane(w.tile_map, cx, cy, x, 0);
        let name = w.proj(projectile).name();
        let made = next_spawn(w, &name);
        let side = w.proj(projectile).side;
        let level =
            packed_level::level(packed_level::pack(w.proj(projectile).packed_level, &child.rarity));
        let spawned = character_entity::spawned_in_lane(
            w,
            child.clone(),
            format!("{name}_{made}"),
            side,
            cx,
            cy,
            level,
            child_lane,
        );
        if data.spawn_const_priority {
            w.we_mut(spawned).view.squared_distance_reduction = (i * 20) * (i * 20);
        }
        if data.spawn_character_deploy_time_ms >= 1 {
            character_entity::deploy_for(w, spawned, data.spawn_character_deploy_time_ms);
        }
        if w.proj(projectile).clone {
            character_entity::mark_clone(w, spawned, None);
        }
        w.ch_mut(spawned).deploy_index = w.proj(projectile).deploy_index;
        w.we_mut(spawned).cast_id = w.proj(projectile).cast_id;
        w.ch_mut(spawned).set_start_on_admission();
        entity_holder::add_registered(w, spawned);
        let tick = w.tick;
        let (source_id, child_id) = (w.base_id(projectile), w.base_id(spawned));
        w.events.character_spawned(tick, source_id, child_id, cx, cy);
        let view = &w.we(spawned).view;
        if view.z + view.height_offset == 0 {
            let grid = &w.grid;
            let packed = relocation::relocate(grid.width, grid.height, view.x, view.y, -1, |c, r| {
                grid.water(c, r)
            });
            let view = &mut w.we_mut(spawned).view;
            view.x = relocation::unpack_x(packed);
            view.y = relocation::unpack_y(packed);
        }
    }
}

pub fn buff_death_spawns(w: &mut BattleWorld, dying: EntityRef) {
    // Buildings carry no buffs to spawn from; every WorldEntity has the component.
    if w.we(dying).data.building {
        return;
    }
    for instance in w.we(dying).buffs.items.clone() {
        let buff = instance.buff.clone();
        let Some(death_spawn) = buff.death_spawn.as_deref() else {
            continue;
        };
        let child = spawned_row(w, death_spawn);
        let ring = buff.death_spawn_radius != 0 && client_17_456::plays(w.records().tables().version());
        if ring && w.we(dying).data.death_spawn_min_radius != 0 {
            crate::refuse!(
                "{} died carrying {}, whose death spawn ring takes a radius drawn by the carrier's DeathSpawnMinRadius (libg 0x12b0aac), which is not modelled",
                w.we(dying).name(),
                buff.name
            );
        }
        if (buff.death_spawn_radius != 0 && !ring) || child.building || child.spawn_pathfind_speed != 0 {
            crate::refuse!(
                "{} died carrying {}, whose death spawn {} stands on a ring, is a building or paths to its point, which is not modelled",
                w.we(dying).name(),
                buff.name,
                child.name
            );
        }
        let side = if !buff.death_spawn_is_enemy {
            w.we(dying).side()
        } else {
            w.enemy_side(w.we(dying).side())
        };
        let from_x = w.we(dying).view.x;
        let from_y = w.we(dying).view.y;
        let mut made = Vec::new();
        let pushback = ring && w.we(dying).data.death_spawn_pushback;
        for i in 0..buff.death_spawn_count {
            let n = buff.death_spawn_count;
            // libg 0x12abefc sets the ring's turn to a literal 1 degree (0x1302850), so no SpawnAngleShift.
            let at = if ring {
                spawn_placement::ring(from_x, from_y, i, n, n, 1, buff.death_spawn_radius)
            } else {
                spawn_placement::position_reach(
                    from_x,
                    from_y,
                    i,
                    n,
                    buff.death_spawn_same_location,
                    0,
                    w.we(dying).data.collision_radius + child.collision_radius,
                    w.we(dying).side() & 1,
                    w.tile_map.width() * CELL_UNITS,
                    &standing(w, child.collision_radius),
                )
            };
            let x = inset(at[0], w.tile_map.width());
            let y = inset(at[1], w.tile_map.height());
            let name = w.we(dying).name().to_owned();
            let count = next_spawn(w, &name);
            let level = packed_level::level(packed_level::pack(instance.packed_level, &child.rarity));
            let spawned =
                character_entity::spawned(w, child.clone(), format!("{name}_{count}"), side, x, y, level);
            if pushback {
                w.ch_mut(spawned).fly_back_from(from_x, from_y);
            }
            if buff.death_spawn_deploy_delay {
                character_entity::start_deploying(w, spawned);
            }
            if child.deploy_time_ms != 0 {
                character_entity::deploy_for(w, spawned, child.deploy_time_ms);
                let (dir_x, dir_y) = (w.we(dying).view.dir_x, w.we(dying).view.dir_y);
                w.we_mut(spawned).view.dir_x = dir_x;
                w.we_mut(spawned).view.dir_y = dir_y;
            }
            clone_spawn(w, dying, spawned);
            w.ch_mut(spawned).set_start_on_admission();
            entity_holder::add_registered(w, spawned);
            let tick = w.tick;
            let (source_id, child_id) = (w.base_id(dying), w.base_id(spawned));
            w.events.character_spawned(tick, source_id, child_id, x, y);
            made.push(child_id);
        }
        let tick = w.tick;
        let dying_id = w.base_id(dying);
        let rendered = values::buff_instance(w, &instance);
        w.events.buff_death_spawn(tick, dying_id, rendered, &made);
    }
}
