//! Everything the movement pass asks of the rest of the simulation, pulled when needed. Defaults
//! are a lone ground unit walking to a tower.
//!
//! Gotcha: the pass holds the arena (`w`) and the owner's `MovementState` (`m`) mutably during the
//! visit, so a query whose answer reads the owner's live position or component takes them.

use super::contact_rule;
use super::grid_move_entity::GridMoveEntity;
use super::movement_state::MovementState;
use crate::pathfinding::grid::route::Route;
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};

pub trait MovementQueries {
    #[allow(clippy::too_many_arguments)]
    fn search<W: GridEntities + ?Sized>(
        &mut self,
        w: &W,
        start_col: i32,
        start_row: i32,
        goal_col: i32,
        goal_row: i32,
        adjust: i32,
    ) -> Route;

    fn endpoint<W: GridEntities + ?Sized>(
        &self,
        w: &W,
        reference_col: i32,
        reference_row: i32,
        radius: i32,
    ) -> i32;

    fn relocate(&mut self, x: i32, y: i32) -> i32;

    fn cell_test(&self, world_x: i32, world_y: i32) -> i32;

    fn speed_budget<W: GridEntities + ?Sized>(&mut self, w: &W, m: &MovementState) -> i32;

    fn facing_gate<W: GridEntities + ?Sized>(&self, w: &W, m: &MovementState) -> i32;

    fn avoidance_gate<W: GridEntities + ?Sized>(&self, w: &W, m: &MovementState) -> i32;

    fn push_gate<W: GridEntities + ?Sized>(&self, w: &W, m: &MovementState) -> i32;

    fn route_request(&self) -> i32;

    fn attack_range<W: GridEntities + ?Sized>(&self, w: &W) -> i32;

    /// The answer writes `m.work_vector` (route_beyond_reference).
    fn farther<W: GridEntities + ?Sized>(&mut self, w: &W, m: &mut MovementState) -> i32;

    fn owner_side(&self) -> i32;

    fn air(&self) -> i32;

    fn ground(&self) -> i32;

    fn reference_available(&self) -> i32;

    fn grid_width(&self) -> i32;

    fn entity_view<W: GridEntities + ?Sized>(&self, w: &W) -> GridMoveEntity;

    fn game_mode_goal(&self) -> i32 {
        -1
    }

    fn hovering(&self) -> i32 {
        0
    }

    fn has_modifier_component(&self) -> bool {
        false
    }

    fn targeting_present(&self) -> bool {
        true
    }

    fn targeting_lookup(&self) -> bool {
        true
    }

    fn targeting_slot_zero(&self) -> bool {
        true
    }

    fn set_charge_strike(&mut self, _set: bool) {}

    fn targeting_active(&self) -> bool {
        true
    }

    fn touchdown_edge_separate(&self) -> i32 {
        0
    }

    /// Asked only with a reference.
    fn special_waypoint<W: GridEntities + ?Sized>(&self, _w: &W) -> [i32; 2] {
        [0, 0]
    }

    fn touchdown_mode_active(&self) -> i32 {
        0
    }

    fn push_displacement_enabled(&self) -> i32 {
        0
    }

    fn facing_update_suppressed(&self) -> i32 {
        0
    }

    fn charge_range_from_modifiers(&self) -> i32 {
        0
    }

    fn row_speed(&self) -> i32 {
        0
    }

    fn speed_through_modifiers(&self, base: i32) -> i32 {
        base
    }

    fn search_counter(&mut self) -> i32 {
        0
    }

    fn scaled_time_step(&self) -> i32 {
        100
    }

    fn reference_in_range<W: GridEntities + ?Sized>(&self, _w: &W) -> i32 {
        0
    }

    fn owner_side_zero(&self) -> i32 {
        let side = self.owner_side();
        // Gotcha: 2v2 sides 2/3 read as their team here, not their raw side.
        let side = if (2..=3).contains(&side) { side & 1 } else { side };
        if side == 0 {
            1
        } else {
            0
        }
    }

    fn neighbour_accepts_contact<W: GridEntities + ?Sized>(&self, w: &W, other: EntityRef) -> i32 {
        contact_rule::avoidable(w, other)
    }

    fn neighbour_avoidance_blend(&self, _other: EntityRef) -> i32 {
        0
    }

    fn neighbour_special_load_pending(&self, _other: EntityRef) -> i32 {
        0
    }

    /// How many static grid objects the index lacks stand within the aligned-static query of a
    /// ground unit at (x, y) and on its x or y (`UnitStates::grid_extras`).
    fn aligned_static_extras(&self, _x: i32, _y: i32) -> i32 {
        0
    }
}
