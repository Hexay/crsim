//! Working state of one entity's movement component: route, follower timers, push accumulators and
//! the work vector. Plain data; positions, facing, state and flags stay on the entity.

use crate::pathfinding::grid::route::Route;

#[derive(Debug, PartialEq, Eq)]
pub struct MovementState {
    pub target_x: i32,
    pub target_y: i32,
    pub pushback_budget: i32,
    /// The movement component's own countdown, not `GridEntity::block_countdown_ms`.
    pub block_countdown: i32,
    pub pushback_in_flight: i32,
    pub attack_pushback: i32,
    pub explicit_x: i32,
    pub explicit_y: i32,
    pub route: Route,
    pub route_leads_away: i32,
    pub charge_progress: i32,
    pub move_time_ms: i32,
    pub move_time_ms_copy: i32,
    pub avoidance_blend: i32,
    pub dash_stops_in_range: i32,
    pub waypoint_reached: i32,
    pub jump_total_distance: i32,
    /// The landing cell of the jump under way (libg +0x1e8), -1 for none.
    pub jump_target: i32,
    pub dash_time_ms: i32,
    pub jump_heights: Vec<i32>,
    pub jump_absolute_heights: Vec<i32>,
    pub push_x: i32,
    pub push_y: i32,
    pub push_count: i32,
    /// Shared on purpose by the waypoint selector and the displacement: keep one pair.
    pub work_vector: [i32; 2],
    pub push_stuck: i32,
    pub push_unclamped: i32,
    pub route_dir_x: i32,
    pub route_dir_y: i32,
}

impl Clone for MovementState {
    fn clone(&self) -> Self {
        MovementState {
            route: self.route.clone(),
            jump_heights: self.jump_heights.clone(),
            jump_absolute_heights: self.jump_absolute_heights.clone(),
            ..*self
        }
    }

    /// Keeps this state's buffers (see `Route::clone_from`); every other field is plain data.
    fn clone_from(&mut self, source: &Self) {
        let mut route = std::mem::take(&mut self.route);
        let mut jump_heights = std::mem::take(&mut self.jump_heights);
        let mut jump_absolute_heights = std::mem::take(&mut self.jump_absolute_heights);
        route.clone_from(&source.route);
        jump_heights.clone_from(&source.jump_heights);
        jump_absolute_heights.clone_from(&source.jump_absolute_heights);
        *self = MovementState { route, jump_heights, jump_absolute_heights, ..*source };
    }
}

impl Default for MovementState {
    fn default() -> Self {
        MovementState {
            target_x: 0,
            target_y: 0,
            pushback_budget: 0,
            block_countdown: 0,
            pushback_in_flight: 0,
            attack_pushback: 0,
            explicit_x: -1,
            explicit_y: -1,
            route: Route::new(),
            route_leads_away: 0,
            charge_progress: MovementState::CHARGE_INACTIVE,
            move_time_ms: 0,
            move_time_ms_copy: 0,
            avoidance_blend: 0,
            dash_stops_in_range: 1,
            waypoint_reached: 0,
            jump_total_distance: 0,
            jump_target: -1,
            dash_time_ms: 0,
            jump_heights: Vec::new(),
            jump_absolute_heights: Vec::new(),
            push_x: 0,
            push_y: 0,
            push_count: 0,
            work_vector: [0; 2],
            push_stuck: 0,
            push_unclamped: 0,
            route_dir_x: 0,
            route_dir_y: 0,
        }
    }
}

impl MovementState {
    pub const CHARGE_INACTIVE: i32 = -1;
    pub const CHARGE_COMPLETE: i32 = 10000;
    pub const DIRECTION_SCALE: i32 = 256;

    pub fn new() -> Self {
        MovementState::default()
    }

    pub fn for_side(side: i32, x: i32, y: i32) -> Self {
        let mut state = MovementState::new();
        state.target_x = x;
        state.target_y = y;
        // Gotcha: raw side, unverified for 2v2 sides 2/3 (no stem discriminates, b6 sweep); see a pre-route move.
        state.route_dir_y = if side == 0 {
            MovementState::DIRECTION_SCALE
        } else {
            -MovementState::DIRECTION_SCALE
        };
        state
    }

    pub fn set_work_vector(&mut self, x: i32, y: i32) {
        self.work_vector[0] = x;
        self.work_vector[1] = y;
    }

    pub fn clear_push(&mut self) {
        self.push_x = 0;
        self.push_y = 0;
        self.push_count = 0;
        self.push_stuck = 0;
        self.push_unclamped = 0;
    }

    /// Leaves the flight's budget and target as they are, as the standard game does.
    pub fn stop_pushback(&mut self) {
        self.pushback_in_flight = 0;
        self.attack_pushback = 0;
    }
}
