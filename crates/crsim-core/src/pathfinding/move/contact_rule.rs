//! Whether an entity takes part in unit-to-unit contact: the push pass's collision answer, the
//! state-free answer a travelling body asks, and the avoidance handler's answer.

use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::grid_entity_state;

const STATES_WITHOUT_COLLISION: i32 = (1 << grid_entity_state::DASHING)
    | (1 << grid_entity_state::JUMPING)
    | (1 << grid_entity_state::FOLLOWING_REMOVED);

pub fn collides<W: GridEntities + ?Sized>(w: &W, entity: EntityRef) -> i32 {
    let e = w.grid(entity);
    if (e.flags & e.flag_bits.no_check_collisions()) != 0 || e.attached {
        return 0;
    }
    let state = e.state;
    // `1 << state` masks the shift count; a negative state would shift by its low five bits.
    if state <= grid_entity_state::FOLLOWING_REMOVED
        && (1i32.wrapping_shl(state as u32) & STATES_WITHOUT_COLLISION) != 0
    {
        return 0;
    }
    if state == grid_entity_state::DEPLOYING && e.clone {
        return 0;
    }
    if w.beside_another_building(entity) {
        return 0;
    }
    1
}

pub fn collides_in_any_state<W: GridEntities + ?Sized>(w: &W, entity: EntityRef) -> i32 {
    let e = w.grid(entity);
    if (e.flags & e.flag_bits.no_check_collisions()) != 0 || e.attached {
        return 0;
    }
    if w.beside_another_building(entity) {
        0
    } else {
        1
    }
}

pub fn avoidable<W: GridEntities + ?Sized>(w: &W, entity: EntityRef) -> i32 {
    let e = w.grid(entity);
    let state = e.state;
    if state == grid_entity_state::FOLLOWING_REMOVED
        || state == grid_entity_state::FOLLOWING_REMOVED_BUILDING
    {
        return 0;
    }
    if (e.flags & e.flag_bits.no_check_avoidance()) != 0 {
        return 0;
    }
    collides(w, entity)
}
