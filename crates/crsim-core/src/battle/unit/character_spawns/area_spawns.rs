//! An area effect's spawner, its order and its points.

use super::{building_over, inset, next_spawn, spawned_row};
use crate::battle::data::client_17_456;
use crate::battle::entity_holder;
use crate::battle::spawn::spawn_host;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_entity;
use crate::pathfinding::combat::packed_level;
use crate::pathfinding::grid::cell_tests;
use crate::pathfinding::grid::relocation;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::math::fixed_math;

pub fn spawn_order(w: &mut BattleWorld, area_effect: EntityRef, total: i32) -> Vec<i32> {
    let before = w.random.state();
    let mut order: Vec<i32> = (0..total).collect();
    let mut pair = (total * 50).max(1);
    while pair > 0 {
        let i = w.random.next(total, "CharacterSpawns.spawnOrder:1354");
        let j = w.random.next(total, "CharacterSpawns.spawnOrder:1355");
        if i != j {
            order.swap(i as usize, j as usize);
        }
        pair -= 1;
    }
    let tick = w.tick;
    let id = w.base_id(area_effect);
    let after = w.random.state();
    w.events.spawn_ordered(tick, id, &order, before, after);
    order
}

pub fn area_spawn(w: &mut BattleWorld, area_effect: EntityRef, angle: i32, radius: i32) {
    let row = w.aoe(area_effect).data.clone();
    let data = spawned_row(w, row.spawn_character.as_deref().expect("a spawn character"));
    // 17.456: without SpawnClones the spawns are plain units (crafts MEH/MFF, Graveyard_crazy_2).
    let plain = w.records.as_ref().is_some_and(|r| client_17_456::plays(r.tables().version()));
    if data.building
        || data.spawn_pathfind_speed != 0
        || (data.on_starting_action.is_some() && !plain)
        || !(row.spawn_clones || plain)
    {
        crate::refuse!(
            "the area effect {} spawns {}, a building, a unit that paths to its point or starts an action, or not as a clone, which is not modelled",
            spawn_host::name(w, area_effect),
            data.name
        );
    }
    let collision = data.collision_radius;
    let mut angle = angle;
    let mut distance = row.spawn_min_radius
        + w.random.next(radius - collision - row.spawn_min_radius, "CharacterSpawns.areaSpawn:1403");
    let mut at = spawn_point(w, area_effect, angle, distance, collision);
    let mut retries = 0;
    while at[2] != 0 && retries < 5 {
        angle = w.random.next(360, "CharacterSpawns.areaSpawn:1407");
        distance = w.random.next(radius, "CharacterSpawns.areaSpawn:1408");
        at = spawn_point(w, area_effect, angle, distance, collision);
        retries += 1;
    }
    let x = inset(at[0], w.tile_map.width());
    let y = inset(at[1], w.tile_map.height());
    let name = spawn_host::name(w, area_effect);
    let count = next_spawn(w, &name);
    let side = w.aoe(area_effect).side;
    let level = packed_level::level(packed_level::pack(w.aoe(area_effect).packed_level, &data.rarity));
    let child = character_entity::spawned(w, data.clone(), format!("{name}_{count}"), side, x, y, level);
    if row.spawn_time_ms >= 1 {
        character_entity::deploy_for(w, child, row.spawn_time_ms);
    }
    // 17.456 starts it at admission, as an action spawn's.
    if plain {
        w.ch_mut(child).set_start_on_admission();
    }
    entity_holder::add_registered(w, child);
    if row.spawn_clones {
        character_entity::mark_clone(w, child, None);
    }
    let tick = w.tick;
    let (area_id, child_id) = (w.base_id(area_effect), w.base_id(child));
    w.events.character_spawned(tick, area_id, child_id, x, y);
    let state = w.random.state();
    w.events.area_spawned(tick, area_id, child_id, retries, state);
}

pub fn spawn_point(
    w: &BattleWorld,
    area_effect: EntityRef,
    angle: i32,
    distance: i32,
    collision: i32,
) -> Vec<i32> {
    let area = w.aoe(area_effect);
    let x = area.x + fixed_math::sine1024(angle) * distance / 1024;
    let y = area.y + fixed_math::sine1024(angle + 90) * distance / 1024;
    let grid = &w.grid;
    let packed = relocation::relocate(grid.width, grid.height, x, y, -1, |c, r| grid.water(c, r));
    let x = relocation::unpack_x(packed);
    let y = relocation::unpack_y(packed);
    let blocked =
        building_over(w, x, y, collision) || (cell_tests::cell_blocked(&w.grid, x, y) & 1) != 0;
    vec![x, y, i32::from(blocked)]
}
