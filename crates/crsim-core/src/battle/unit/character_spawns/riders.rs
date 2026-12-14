//! A carrier's riders and a spawner's ring turn.

use super::{inset, next_spawn, spawned_row, standing};
use crate::battle::data::client_17_456;
use crate::battle::entity_holder;
use crate::battle::spawn::spawn_placement;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_entity;
use crate::pathfinding::combat::packed_level;
use crate::pathfinding::grid::tile_map::CELL_UNITS;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::math::fixed_math;

pub fn attach_riders(w: &mut BattleWorld, parent: EntityRef) {
    let data = w.ch(parent).entity.data.clone();
    let child = spawned_row(w, data.spawn_character.as_deref().expect("a spawn character"));
    if child.hitpoints <= 0
        || child.building
        || child.spawn_pathfind_speed != 0
        || child.on_starting_action.is_some()
        || child.spawn_attach
        || data.death_spawn_min_radius != 0
    {
        crate::refuse!(
            "{}'s riders {} lack hit points, are a building, path to their point, start an action, carry riders or stand on a drawn ring, which is not modelled",
            w.we(parent).name(),
            child.name
        );
    }
    let libg = w.records.as_ref().is_some_and(|r| client_17_456::plays(r.tables().version()));
    let count = data.spawn_number;
    let radius = data.spawn_radius;
    let from_x = w.we(parent).view.x;
    let from_y = w.we(parent).view.y;
    for i in 0..count {
        let angle = (count - 1 - i) * 360 / count;
        let at = spawn_placement::position_turn(
            from_x,
            from_y,
            i,
            count,
            true,
            radius,
            ring_turn(w, parent),
            data.collision_radius + child.collision_radius,
            w.we(parent).side() & 1,
            w.tile_map.width() * CELL_UNITS,
            &standing(w, child.collision_radius),
        );
        let x = inset(at[0], w.tile_map.width());
        let y = inset(at[1], w.tile_map.height());
        let name = w.we(parent).name().to_owned();
        let made = next_spawn(w, &name);
        let side = w.we(parent).side();
        let level = packed_level::level(packed_level::pack(w.we(parent).packed_level, &child.rarity));
        let rider =
            character_entity::spawned(w, child.clone(), format!("{name}_{made}"), side, x, y, level);
        if data.deploy_time_ms != 0 {
            character_entity::deploy_for(w, rider, data.deploy_time_ms);
            let (dir_x, dir_y) = (w.we(parent).view.dir_x, w.we(parent).view.dir_y);
            w.we_mut(rider).view.dir_x = dir_x;
            w.we_mut(rider).view.dir_y = dir_y;
        }
        if libg {
            registered_unparented(w, rider, parent);
        } else {
            entity_holder::add_registered(w, rider);
        }
        let tick = w.tick;
        let (parent_id, rider_id) = (w.base_id(parent), w.base_id(rider));
        w.events.character_spawned(tick, parent_id, rider_id, x, y);
        character_entity::attach_to(w, rider, parent, angle);
        w.events.rider_attached(tick, parent_id, rider_id, i, angle);
    }
}

/// 17.456: SpawnRequest_place 0x12b0aac adds the rider (EntityHolder_addDeferred -> EntityHolder_add's visit, so
/// one unparented Movement_update) with the facing its deploy branch copied from the carrier, before it sets the
/// parent; the visit's step and facing stay. Character_setState 0x12a4c58 places riders before it enables the
/// carrier's movement, so the visit meets the carrier as an obstacle.
fn registered_unparented(w: &mut BattleWorld, rider: EntityRef, carrier: EntityRef) {
    let moving = std::mem::replace(&mut w.we_mut(carrier).view.movement_active, false);
    entity_holder::add_registered(w, rider);
    w.we_mut(carrier).view.movement_active = moving;
}

pub fn ring_turn(w: &BattleWorld, source: EntityRef) -> i32 {
    let source = w.we(source);
    let shift = source.data.spawn_angle_shift;
    if shift == 0 {
        return 0;
    }
    shift + fixed_math::angle_of_vector(source.view.dir_x, source.view.dir_y)
}
