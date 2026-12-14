//! The `MovementQueries` answers themselves (see the parent for which are read at `new`).

use super::{ArenaRef, GridMovementQueries, hovers};
use crate::pathfinding::grid::cell_tests;
use crate::pathfinding::grid::grid_search_service;
use crate::pathfinding::grid::pathfinding_globals;
use crate::pathfinding::grid::reference_endpoint;
use crate::pathfinding::grid::relocation;
use crate::pathfinding::grid::route::Route;
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::grid_entity_state;
use crate::pathfinding::grid_unit_state::UnitStates;
use crate::pathfinding::math::fixed_math;
use crate::pathfinding::r#move::aligned_static_check;
use crate::pathfinding::r#move::grid_move_entity::GridMoveEntity;
use crate::pathfinding::r#move::movement_gates;
use crate::pathfinding::r#move::movement_queries::MovementQueries;
use crate::pathfinding::r#move::movement_state::MovementState;
use crate::pathfinding::r#move::route_beyond_reference;
use crate::pathfinding::r#move::speed_budget;
use crate::pathfinding::r#move::speed_globals::SpeedGlobals;
use crate::pathfinding::target::attack_range;
use crate::pathfinding::target::range_test;

impl<S: UnitStates> MovementQueries for GridMovementQueries<'_, S> {
    fn game_mode_goal(&self) -> i32 {
        self.touchdown_goal.unwrap_or(-1)
    }

    fn touchdown_mode_active(&self) -> i32 {
        i32::from(self.touchdown_goal.is_some())
    }

    fn touchdown_edge_separate(&self) -> i32 {
        i32::from(pathfinding_globals::LOGIC_TOUCHDOWN_BUILDING_ON_EDGE_SEPARATE)
    }

    fn has_modifier_component(&self) -> bool {
        self.modifier_component
    }

    fn row_speed(&self) -> i32 {
        self.speed_config.speed
    }

    fn speed_through_modifiers(&self, base: i32) -> i32 {
        speed_budget::speed_modifier(&self.speed_percents, base)
    }

    fn charge_range_from_modifiers(&self) -> i32 {
        self.charge_range_from_modifiers
    }

    fn scaled_time_step(&self) -> i32 {
        self.follower_step
    }

    fn search<W: GridEntities + ?Sized>(
        &mut self,
        w: &W,
        start_col: i32,
        start_row: i32,
        goal_col: i32,
        goal_row: i32,
        adjust: i32,
    ) -> Route {
        let entity = w.grid(self.owner);
        grid_search_service::search_with_buffers(
            self.grid,
            self.buffers,
            self.costs,
            entity.state,
            entity.lane,
            hovers(entity, self.movement_config),
            self.movement_config.jump_enabled,
            start_col,
            start_row,
            goal_col,
            goal_row,
            adjust,
        )
        .route
    }

    fn endpoint<W: GridEntities + ?Sized>(
        &self,
        w: &W,
        reference_col: i32,
        reference_row: i32,
        radius: i32,
    ) -> i32 {
        let entity = w.grid(self.owner);
        let Some(point) = self.reference else {
            return -1;
        };
        let grid = self.grid;
        reference_endpoint::select_endpoint_in_bounds(
            grid.width,
            grid.height,
            entity.x,
            entity.y,
            reference_col,
            reference_row,
            point.x,
            radius,
            entity.air,
            pathfinding_globals::KS_POS_TO_TARGET_FLYING_NO_WATER,
            pathfinding_globals::KS_POS_TO_TARGET_GROUND_AVOID_BUILDINGS,
            &|x: i32, y: i32| fixed_math::squared_distance(point.x, point.y, x, y),
            &|col: i32, row: i32| grid.water(col, row),
            &|col: i32, row: i32| cell_tests::overlay_blocks(grid, col, row),
        )
    }

    fn hovering(&self) -> i32 {
        if self.snapshot.hovers { 1 } else { 0 }
    }

    fn relocate(&mut self, x: i32, y: i32) -> i32 {
        let grid = self.grid;
        let packed =
            relocation::relocate(grid.width, grid.height, x, y, -1, |col: i32, row: i32| {
                grid.water(col, row)
            });
        self.relocations.push([x, y, packed & 0xffff, packed >> 16]);
        packed
    }

    fn cell_test(&self, world_x: i32, world_y: i32) -> i32 {
        cell_tests::cell_blocked(self.grid, world_x, world_y)
    }

    fn targeting_lookup(&self) -> bool {
        self.targeting.targeting_component_active
    }

    fn set_charge_strike(&mut self, set: bool) {
        self.targeting.charge_strike = set;
    }

    fn speed_budget<W: GridEntities + ?Sized>(&mut self, w: &W, m: &MovementState) -> i32 {
        self.last_speed_budget = speed_budget::speed_budget(
            &self.speed_inputs(w, m),
            self.speed_config,
            &SpeedGlobals::standard(),
        );
        self.last_speed_budget
    }

    fn facing_gate<W: GridEntities + ?Sized>(&self, w: &W, m: &MovementState) -> i32 {
        movement_gates::facing_gate(&self.speed_inputs(w, m))
    }

    fn avoidance_gate<W: GridEntities + ?Sized>(&self, w: &W, m: &MovementState) -> i32 {
        movement_gates::avoidance_gate(&self.speed_inputs(w, m))
    }

    fn push_gate<W: GridEntities + ?Sized>(&self, w: &W, m: &MovementState) -> i32 {
        movement_gates::push_gate(&self.speed_inputs(w, m), self.speed_config)
    }

    fn route_request(&self) -> i32 {
        let state = self.snapshot.state;
        if state == grid_entity_state::MOVING
            || state == grid_entity_state::SPAWN_PATHFIND
            || state == grid_entity_state::INGAME_PATHFIND
        {
            1
        } else {
            0
        }
    }

    fn attack_range<W: GridEntities + ?Sized>(&self, w: &W) -> i32 {
        attack_range::attack_range_with_radius(Some(&*self.targeting), &ArenaRef(w))
    }

    fn special_waypoint<W: GridEntities + ?Sized>(&self, w: &W) -> [i32; 2] {
        let owner = w.grid(self.owner);
        let reference = self
            .reference
            .expect("the special waypoint is asked only with a reference");
        let mut toward = [owner.x - reference.x, owner.y - reference.y];
        if fixed_math::guarded_distance(toward[0], toward[1]) == 0 {
            toward[1] = 1;
        }
        fixed_math::normalize(&mut toward, self.attack_range(w));
        [reference.x + toward[0], reference.y + toward[1]]
    }

    /// A missing reference is passed on; only a route of two or more nodes needs it.
    fn farther<W: GridEntities + ?Sized>(&mut self, w: &W, m: &mut MovementState) -> i32 {
        let Some(reference) = self.reference else {
            assert!(
                m.route.size() < 2,
                "farther is asked with a route but no reference"
            );
            return 0;
        };
        route_beyond_reference::route_beyond_reference(m, w, self.owner, reference, self.grid.width)
    }

    fn owner_side(&self) -> i32 {
        self.snapshot.side
    }

    fn air(&self) -> i32 {
        if self.snapshot.air { 1 } else { 0 }
    }

    fn ground(&self) -> i32 {
        if self.snapshot.air { 0 } else { 1 }
    }

    fn reference_available(&self) -> i32 {
        if self.reference.is_none() { 0 } else { 1 }
    }

    fn reference_in_range<W: GridEntities + ?Sized>(&self, w: &W) -> i32 {
        let targeting = &*self.targeting;
        let Some(target) = targeting.reference else {
            return 0;
        };
        if range_test::reference_in_range(targeting, target, 0, &ArenaRef(w)) {
            1
        } else {
            0
        }
    }

    fn grid_width(&self) -> i32 {
        self.grid.width
    }

    fn entity_view<W: GridEntities + ?Sized>(&self, w: &W) -> GridMoveEntity {
        GridMoveEntity::of(&ArenaRef(w), self.owner, self.movement_config)
    }

    fn neighbour_avoidance_blend(&self, other: EntityRef) -> i32 {
        self.neighbour_states.neighbour_fields(other).map_or(0, |(blend, _)| blend)
    }

    fn neighbour_special_load_pending(&self, other: EntityRef) -> i32 {
        match self.neighbour_states.neighbour_fields(other) {
            Some((_, true)) => 1,
            _ => 0,
        }
    }

    fn aligned_static_extras(&self, x: i32, y: i32) -> i32 {
        let inside = |&&(ex, ey, r): &&(i32, i32, i32)| {
            let reach = r + aligned_static_check::QUERY_RADIUS;
            (ex == x || ey == y) && fixed_math::guarded_sum_of_squares(ex - x, ey - y) < reach * reach
        };
        self.neighbour_states.grid_extras().iter().filter(inside).count() as i32
    }
}
