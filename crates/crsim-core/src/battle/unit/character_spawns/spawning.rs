//! spawnCharacters, single and activation spawns.

use std::sync::Arc;

use super::riders::ring_turn;
use super::{clone_spawn, inset, next_spawn, refuse_unestablished, spawned_row, standing};
use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::action_owner::name_of;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::data::client_17_456;
use crate::battle::entity_holder;
use crate::battle::spawn::spawn_arguments::SpawnArguments;
use crate::battle::spawn::spawn_host;
use crate::battle::spawn::spawn_placement;
use crate::battle::spawn::spawn_row::SOURCE_LEVEL;
use crate::battle::unit::area_effect_entity;
use crate::battle::unit::battle_world::{BattleWorld, DEATH_SPAWN_IMMUNE_FIRST_TICK, Slot};
use crate::battle::unit::unit_data::UnitData;
use crate::battle::unit::{character_entity, world_entity};
use crate::pathfinding::combat::packed_level;
use crate::pathfinding::grid::lane_assignment;
use crate::pathfinding::grid_entities::EntityRef;

pub fn spawn_characters(
    w: &mut BattleWorld,
    source: EntityRef,
    arguments: &SpawnArguments,
) -> Vec<EntityRef> {
    let data = arguments.configuration.clone();
    refuse_unestablished(w, source, arguments, &data);
    let own_row = w.as_we(source).is_some_and(|e| e.is_character());
    let turn = if arguments.radius != 0 && own_row { ring_turn(w, source) } else { 0 };
    let pushback =
        arguments.spawn_pushback || (own_row && w.we(source).data.death_spawn_pushback);
    let (reach, team) = if arguments.radius == 0 && !arguments.no_offset {
        (front_reach(w, source, &data), spawn_host::side(w, source) & 1)
    } else {
        (spawn_placement::NO_REACH, 0)
    };
    let width = w.tile_map.width_units();
    let mut made = Vec::new();
    for i in 0..arguments.count {
        let mut at = spawn_placement::position_turn(
            arguments.x,
            arguments.y,
            i,
            arguments.count,
            arguments.no_offset,
            arguments.radius,
            turn,
            reach,
            team,
            width,
            &standing(w, data.collision_radius),
        );
        if arguments.radius != 0 && arguments.const_priority {
            let lane = lane_assignment::lane(w.tile_map, arguments.x, arguments.y, -1, 0);
            let tick = w.tick;
            let source_id = w.base_id(source);
            w.events.ring_lane_asked(tick, source_id, arguments.x, arguments.y, lane);
            let team = spawn_host::side(w, source) & 1;
            at = spawn_placement::mirrored(&at, arguments.x, arguments.y, lane, team);
        }
        let x = inset(at[0], w.tile_map.width());
        let y = inset(at[1], w.tile_map.height());
        let level = if arguments.level == SOURCE_LEVEL {
            spawn_host::packed_level(w, source)
        } else {
            arguments.level
        };
        let name = spawn_host::name(w, source);
        let count = next_spawn(w, &name);
        let side = spawn_host::side(w, source);
        let level = packed_level::level(packed_level::pack(level, &data.rarity));
        let child =
            character_entity::spawned(w, data.clone(), format!("{name}_{count}"), side, x, y, level);
        if arguments.radius != 0 && pushback {
            w.ch_mut(child).fly_back_from(arguments.x, arguments.y);
        }
        if arguments.const_priority {
            w.we_mut(child).view.squared_distance_reduction = (i * 80) * (i * 80);
        }
        if arguments.use_deploy || deploys_without_asking(&data, arguments.deploy_time_ms) {
            character_entity::start_deploying(w, child);
        }
        if arguments.deploy_time_ms != 0 {
            character_entity::deploy_for(w, child, arguments.deploy_time_ms);
            // A character source hands the child its facing; any other source a vector of its
            // team's direction along the length, of length 1, not 256.
            let (dir_x, dir_y) = match w.as_ch(source) {
                Some(character) => (character.entity.view.dir_x, character.entity.view.dir_y),
                None => (0, area_effect_entity::y_direction(side)),
            };
            w.we_mut(child).view.dir_x = dir_x;
            w.we_mut(child).view.dir_y = dir_y;
        }
        clone_spawn(w, source, child);
        w.ch_mut(child).set_start_on_admission();
        entity_holder::add_registered(w, child);
        if arguments.death_spawn && DEATH_SPAWN_IMMUNE_FIRST_TICK {
            w.ch_mut(child).start_spawn_immunity();
        }
        let tick = w.tick;
        let (source_id, child_id) = (w.base_id(source), w.base_id(child));
        w.events.character_spawned(tick, source_id, child_id, x, y);
        if let Some(action) = arguments.action {
            let action = on_spawned_action(w, child, action);
            let holder = world_entity::action_holder(w, child);
            let cause = spawn_host::action_holder(w, source);
            action_holder::schedule_caused(w, holder, action, OWN_DELAY, false, Some(cause));
        }
        made.push(child);
        let actions = spawn_host::action_holder(w, source);
        action_holder::child_spawned(w, actions, child_id);
    }
    made
}

/// ActionToRunOnSpawned as the child runs it. 17.456: libg evaluates an instance's expressions on its
/// holder's object (ActionHolder_runPass 0x129e4f0, env vt+0x40), so the subtree is rebuilt on the child's
/// binding; 16.635 runs the spawner's sibling (binding-reading subtrees refuse at build).
pub fn on_spawned_action(w: &mut BattleWorld, child: EntityRef, action: ActionRef) -> ActionRef {
    if !client_17_456::plays(w.records().tables().version()) {
        return action;
    }
    let name = name_of(w, action);
    world_entity::build_action(w, child, &name)
}

/// 17.456 only: libg's spawn placement (0x12b0aac) puts radius-0 children of a Count > 1 spawn the source's
/// radius (vt+0xa0) plus their collision radius in front. A projectile's radius is 0 (0x12b9760), a
/// character's its collision radius (0x12a8808); an area effect's (0x129f214) is conditional, so refused.
fn front_reach(w: &BattleWorld, source: EntityRef, child: &Arc<UnitData>) -> i32 {
    if !client_17_456::plays(w.records().tables().version()) {
        return spawn_placement::NO_REACH;
    }
    let source_radius = match w.slot(source) {
        Slot::Projectile(_) => 0,
        Slot::Character(_) | Slot::Tower(_) => w.we(source).data.collision_radius,
        Slot::AreaEffect(_) | Slot::ActionOwner(_) => crate::refuse!(
            "{} spawns {} with no radius in front of an area effect or action owner, whose radius is not modelled",
            spawn_host::name(w, source),
            child.name
        ),
    };
    source_radius + child.collision_radius
}

pub fn deploys_without_asking(data: &Arc<UnitData>, spawn_deploy_time_ms: i32) -> bool {
    let deploy_time_ms =
        if spawn_deploy_time_ms > 0 { spawn_deploy_time_ms } else { data.deploy_time_ms };
    data.hitpoints == 0 && deploy_time_ms >= 1 && data.spawn_pathfind_speed == 0
}

pub fn spawn_one(w: &mut BattleWorld, source: EntityRef, row: &str, x: i32, y: i32) {
    let data = spawned_row(w, row);
    // 17.456: the hut's spawn (0x12dd404) is added deferred, so admission runs its starting action.
    let admits_start = w.records.as_ref().is_some_and(|r| client_17_456::plays(r.tables().version()));
    if data.building || data.spawn_pathfind_speed != 0 || data.on_starting_action.is_some() && !admits_start {
        crate::refuse!(
            "{} spawns {}, a building, a unit that paths to its point or one with a starting action, which is not modelled",
            w.we(source).name(),
            row
        );
    }
    let at = spawn_placement::position(x, y, 0, 1, true, 0, &standing(w, data.collision_radius));
    let cx = inset(at[0], w.tile_map.width());
    let cy = inset(at[1], w.tile_map.height());
    let name = w.we(source).name().to_owned();
    let count = next_spawn(w, &name);
    let side = w.we(source).side();
    let level = packed_level::level(packed_level::pack(w.we(source).packed_level, &data.rarity));
    let child = character_entity::spawned(w, data.clone(), format!("{name}_{count}"), side, cx, cy, level);
    character_entity::start_deploying(w, child);
    if admits_start {
        w.ch_mut(child).set_start_on_admission();
    }
    entity_holder::add(w, child);
    if DEATH_SPAWN_IMMUNE_FIRST_TICK {
        w.ch_mut(child).start_spawn_immunity();
    }
    let tick = w.tick;
    let (source_id, child_id) = (w.base_id(source), w.base_id(child));
    w.events.character_spawned(tick, source_id, child_id, cx, cy);
}

pub fn activation_spawn(w: &mut BattleWorld, unit: EntityRef, row: &str) {
    let data = spawned_row(w, row);
    if (data.building && data.hitpoints > 0)
        || data.spawn_pathfind_speed != 0
        || data.on_starting_action.is_some()
        || data.hitpoints <= 0 && data.range != 0
    {
        crate::refuse!(
            "{}'s ability leaves {}, a building with hit points, a unit that paths to its point or starts an action, or an object without hit points with a range, which is not modelled",
            w.we(unit).name(),
            row
        );
    }
    let (ux, uy) = (w.we(unit).view.x, w.we(unit).view.y);
    let at = spawn_placement::position(ux, uy, 0, 1, true, 0, &standing(w, data.collision_radius));
    let x = inset(at[0], w.tile_map.width());
    let y = inset(at[1], w.tile_map.height());
    let name = w.we(unit).name().to_owned();
    let count = next_spawn(w, &name);
    let side = w.we(unit).side();
    let level = packed_level::level(packed_level::pack(w.we(unit).packed_level, &data.rarity));
    let child = character_entity::spawned(w, data.clone(), format!("{name}_{count}"), side, x, y, level);
    character_entity::start_deploying(w, child);
    entity_holder::add(w, child);
    if DEATH_SPAWN_IMMUNE_FIRST_TICK {
        w.ch_mut(child).start_spawn_immunity();
    }
    let tick = w.tick;
    let (source_id, child_id) = (w.base_id(unit), w.base_id(child));
    w.events.character_spawned(tick, source_id, child_id, x, y);
}
