//! Replaces an entity's route with the single clamped cell of one point, as a river jump and a
//! dash set their destination, and points the route direction at it.

use super::direction_initializer::direction_init;
use super::movement_config::MovementConfig;
use super::movement_state::MovementState;
use crate::pathfinding::grid::route::Route;
use crate::pathfinding::grid::tile_map::CELL_UNITS;
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};

#[allow(clippy::too_many_arguments)]
pub fn set(
    component: &mut MovementState,
    w: &(impl GridEntities + ?Sized),
    owner: EntityRef,
    config: &MovementConfig,
    x: i32,
    y: i32,
    stops_in_range: i32,
    width: i32,
    height: i32,
) {
    let column = clamped_cell(x, width);
    let row = clamped_cell(y, height);
    component.route = Route::of(&[row * width + column]);
    direction_init(component, w, owner, width);
    // With no fixed dash distance, which no row sets, the flag decides.
    component.dash_stops_in_range = if config.jump_height != 0 {
        0
    } else {
        stops_in_range & 1
    };
}

/// Unsigned quotient, capped with a signed comparison; at or below 499 is cell 0.
fn clamped_cell(coordinate: i32, size: i32) -> i32 {
    let mut cell = (u64::from(coordinate as u32) / CELL_UNITS as u64) as i32;
    cell = cell.min(size - 1);
    if coordinate > CELL_UNITS - 1 {
        cell
    } else {
        0
    }
}
