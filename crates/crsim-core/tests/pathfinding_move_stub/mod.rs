//! StubMovementQueries: answers as plain fields, defaulting to a ground troop walking the standard
//! arena with its route asked for. Also records every search, for the route preparation tests.
#![allow(dead_code)]

use std::collections::BTreeMap;

use crsim_core::pathfinding::grid::route::Route;
use crsim_core::pathfinding::grid_entities::{EntityRef, GridEntities};
use crsim_core::pathfinding::r#move::grid_move_entity::GridMoveEntity;
use crsim_core::pathfinding::r#move::movement_queries::MovementQueries;
use crsim_core::pathfinding::r#move::movement_state::MovementState;
use crsim_core::pathfinding::r#move::speed_budget::speed_modifier;

#[derive(Clone, Debug)]
pub struct StubMovementQueries {
    pub speed_budget: i32,
    pub facing_gate: i32,
    pub avoidance_gate: i32,
    pub push_gate: i32,
    pub route_request: i32,
    pub attack_range: i32,
    pub farther: i32,
    pub owner_side: i32,
    pub air: i32,
    pub ground: i32,
    pub reference_available: i32,
    pub reference_in_range: i32,
    pub special_waypoint: [i32; 2],
    pub grid_width: i32,
    pub cell_test: i32,
    pub relocate: i32,
    pub endpoint: i32,
    pub game_mode_goal: i32,
    pub has_modifier_component: bool,
    pub charge_range_from_modifiers: i32,
    pub row_speed: i32,
    pub speed_percents: Vec<i32>,
    pub touchdown_mode_active: i32,
    pub touchdown_edge_separate: i32,
    pub push_displacement_enabled: i32,
    pub facing_update_suppressed: i32,
    pub hovering: i32,
    pub search_result: Route,
    pub neighbour_contact: BTreeMap<EntityRef, i32>,
    pub neighbour_blend: BTreeMap<EntityRef, i32>,
    pub neighbour_special_load: BTreeMap<EntityRef, i32>,
    pub entity_view: GridMoveEntity,
    /// `{startCol, startRow, goalCol, goalRow, adjust}` of every search, in order.
    pub searches: Vec<[i32; 5]>,
}

impl Default for StubMovementQueries {
    fn default() -> Self {
        StubMovementQueries {
            speed_budget: 0,
            facing_gate: 1,
            avoidance_gate: 0,
            push_gate: 0,
            route_request: 1,
            attack_range: 1700,
            farther: 0,
            owner_side: 0,
            air: 0,
            ground: 1,
            reference_available: 1,
            reference_in_range: 0,
            special_waypoint: [0, 0],
            grid_width: 36,
            cell_test: 0,
            relocate: 0,
            endpoint: -1,
            game_mode_goal: -1,
            has_modifier_component: false,
            charge_range_from_modifiers: 0,
            row_speed: 0,
            speed_percents: Vec::new(),
            touchdown_mode_active: 0,
            touchdown_edge_separate: 0,
            push_displacement_enabled: 0,
            facing_update_suppressed: 0,
            hovering: 0,
            search_result: Route::new(),
            neighbour_contact: BTreeMap::new(),
            neighbour_blend: BTreeMap::new(),
            neighbour_special_load: BTreeMap::new(),
            entity_view: GridMoveEntity {
                kind: 5,
                state: 1,
                air: false,
                water_permission: false,
            },
            searches: Vec::new(),
        }
    }
}

impl MovementQueries for StubMovementQueries {
    fn search<W: GridEntities + ?Sized>(
        &mut self,
        _w: &W,
        start_col: i32,
        start_row: i32,
        goal_col: i32,
        goal_row: i32,
        adjust: i32,
    ) -> Route {
        self.searches
            .push([start_col, start_row, goal_col, goal_row, adjust]);
        self.search_result.clone()
    }

    fn endpoint<W: GridEntities + ?Sized>(
        &self,
        _w: &W,
        _col: i32,
        _row: i32,
        _radius: i32,
    ) -> i32 {
        self.endpoint
    }

    fn relocate(&mut self, _x: i32, _y: i32) -> i32 {
        self.relocate
    }

    fn cell_test(&self, _x: i32, _y: i32) -> i32 {
        self.cell_test
    }

    fn speed_budget<W: GridEntities + ?Sized>(&mut self, _w: &W, _m: &MovementState) -> i32 {
        self.speed_budget
    }

    fn facing_gate<W: GridEntities + ?Sized>(&self, _w: &W, _m: &MovementState) -> i32 {
        self.facing_gate
    }

    fn avoidance_gate<W: GridEntities + ?Sized>(&self, _w: &W, _m: &MovementState) -> i32 {
        self.avoidance_gate
    }

    fn push_gate<W: GridEntities + ?Sized>(&self, _w: &W, _m: &MovementState) -> i32 {
        self.push_gate
    }

    fn route_request(&self) -> i32 {
        self.route_request
    }

    fn attack_range<W: GridEntities + ?Sized>(&self, _w: &W) -> i32 {
        self.attack_range
    }

    fn farther<W: GridEntities + ?Sized>(&mut self, _w: &W, _m: &mut MovementState) -> i32 {
        self.farther
    }

    fn owner_side(&self) -> i32 {
        self.owner_side
    }

    fn air(&self) -> i32 {
        self.air
    }

    fn ground(&self) -> i32 {
        self.ground
    }

    fn reference_available(&self) -> i32 {
        self.reference_available
    }

    fn grid_width(&self) -> i32 {
        self.grid_width
    }

    fn entity_view<W: GridEntities + ?Sized>(&self, _w: &W) -> GridMoveEntity {
        self.entity_view
    }

    fn game_mode_goal(&self) -> i32 {
        self.game_mode_goal
    }

    fn hovering(&self) -> i32 {
        self.hovering
    }

    fn has_modifier_component(&self) -> bool {
        self.has_modifier_component
    }

    fn special_waypoint<W: GridEntities + ?Sized>(&self, _w: &W) -> [i32; 2] {
        self.special_waypoint
    }

    fn touchdown_mode_active(&self) -> i32 {
        self.touchdown_mode_active
    }

    fn touchdown_edge_separate(&self) -> i32 {
        self.touchdown_edge_separate
    }

    fn push_displacement_enabled(&self) -> i32 {
        self.push_displacement_enabled
    }

    fn facing_update_suppressed(&self) -> i32 {
        self.facing_update_suppressed
    }

    fn charge_range_from_modifiers(&self) -> i32 {
        self.charge_range_from_modifiers
    }

    fn row_speed(&self) -> i32 {
        self.row_speed
    }

    fn speed_through_modifiers(&self, base: i32) -> i32 {
        speed_modifier(&self.speed_percents, base)
    }

    fn reference_in_range<W: GridEntities + ?Sized>(&self, _w: &W) -> i32 {
        self.reference_in_range
    }

    fn neighbour_accepts_contact<W: GridEntities + ?Sized>(&self, _w: &W, other: EntityRef) -> i32 {
        self.neighbour_contact.get(&other).copied().unwrap_or(1)
    }

    fn neighbour_avoidance_blend(&self, other: EntityRef) -> i32 {
        self.neighbour_blend.get(&other).copied().unwrap_or(0)
    }

    fn neighbour_special_load_pending(&self, other: EntityRef) -> i32 {
        self.neighbour_special_load
            .get(&other)
            .copied()
            .unwrap_or(0)
    }
}
