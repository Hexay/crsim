//! 1 when some route node lies strictly farther from the reference than the entity does, scanned
//! from the next waypoint back to the goal; fewer than two nodes answer 0.

use super::movement_state::MovementState;
use super::reference_point::ReferencePoint;
use crate::pathfinding::grid::tile_map::CELL_UNITS;
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::math::fixed_math;

/// Leaves the last measured vector in the work vector, which callers see.
pub fn route_beyond_reference(
    component: &mut MovementState,
    w: &(impl GridEntities + ?Sized),
    owner: EntityRef,
    reference: ReferencePoint,
    width: i32,
) -> i32 {
    if component.route.size() < 2 {
        return 0;
    }
    let o = w.grid(owner);
    component.set_work_vector(reference.x - o.x, reference.y - o.y);
    let baseline = fixed_math::guarded_distance(component.work_vector[0], component.work_vector[1]);
    let mut index = component.route.size() - 1;
    while index >= 0 {
        let node = component.route.get(index);
        let row = fixed_math::div_or_zero(node, width);
        let col = node - row * width;
        component.set_work_vector(
            col * CELL_UNITS + CELL_UNITS / 2 - reference.x,
            row * CELL_UNITS + CELL_UNITS / 2 - reference.y,
        );
        if fixed_math::guarded_distance(component.work_vector[0], component.work_vector[1])
            > baseline
        {
            return 1;
        }
        index -= 1;
    }
    0
}
