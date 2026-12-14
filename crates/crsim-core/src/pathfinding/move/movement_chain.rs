//! The wiring between the movement visit and the passes it drives: each pass runs where the visit
//! announces it, and everything else is recorded by name in `markers`.
//!
//! Gotcha: the chain does not hold the component, the owner or the queries: those are
//! mutable state the passes take too, so every chain method that runs a pass or hands a request
//! on takes them as arguments instead; callers always hand in the same ones the visit works on.

use super::aligned_static_check;
use super::avoidance_handler;
use super::direction_initializer;
use super::displacement;
use super::movement_config::MovementConfig;
use super::movement_globals::MovementGlobals;
use super::movement_outcome::MovementOutcome;
use super::movement_queries::MovementQueries;
use super::movement_requests::{MovementRequests, NoRequests};
use super::movement_state::MovementState;
use super::neighbour_query::{self, FixedNeighbourQuery, NeighbourQuery};
use super::push_pass;
use super::reference_point::ReferencePoint;
use super::route_follower;
use super::route_preparation;
use crate::pathfinding::grid::cell_grid::CellGrid;
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};

#[derive(Debug)]
pub struct MovementChain<'a, N, R = NoRequests> {
    pub grid: &'a CellGrid,
    pub config: &'a MovementConfig,
    pub globals: &'a MovementGlobals,
    pub reference: Option<&'a ReferencePoint>,
    pub neighbours: N,
    /// None when the chain records nothing.
    markers: Option<Vec<String>>,
    /// None only records the requests.
    requests: Option<&'a mut R>,
}

impl<'a, N> MovementChain<'a, N> {
    pub fn new(
        grid: &'a CellGrid,
        config: &'a MovementConfig,
        globals: &'a MovementGlobals,
        reference: Option<&'a ReferencePoint>,
        neighbours: N,
    ) -> Self {
        MovementChain {
            grid,
            config,
            globals,
            reference,
            neighbours,
            markers: Some(Vec::new()),
            requests: None,
        }
    }
}

impl<'a> MovementChain<'a, FixedNeighbourQuery> {
    /// A chain over a fixed neighbour list: both passes see `others` whatever they ask.
    pub fn with_others(
        grid: &'a CellGrid,
        config: &'a MovementConfig,
        globals: &'a MovementGlobals,
        reference: Option<&'a ReferencePoint>,
        others: Vec<EntityRef>,
    ) -> Self {
        MovementChain::new(
            grid,
            config,
            globals,
            reference,
            neighbour_query::fixed(others),
        )
    }
}

impl<'a, N, R> MovementChain<'a, N, R> {
    pub fn with_requests<R2>(self, requests: &'a mut R2) -> MovementChain<'a, N, R2> {
        MovementChain {
            grid: self.grid,
            config: self.config,
            globals: self.globals,
            reference: self.reference,
            neighbours: self.neighbours,
            markers: self.markers,
            requests: Some(requests),
        }
    }

    pub fn without_markers(mut self) -> Self {
        self.markers = None;
        self
    }

    /// Records a state request under its name and hands it to the owner, which applies it at once.
    pub fn request_state<W: GridEntities + ?Sized>(
        &mut self,
        w: &mut W,
        component: &mut MovementState,
        name: &str,
        state: i32,
    ) where
        R: MovementRequests<W>,
    {
        self.record(name);
        if let Some(requests) = self.requests.as_deref_mut() {
            requests.request_state(w, component, state);
        }
    }

    pub fn dash_landed<W: GridEntities + ?Sized>(&mut self, w: &mut W, component: &mut MovementState)
    where
        R: MovementRequests<W>,
    {
        self.record("on_stop");
        if let Some(requests) = self.requests.as_deref_mut() {
            requests.dash_landed(w, component);
        }
    }

    pub fn start_charging<W: GridEntities + ?Sized>(
        &mut self,
        w: &mut W,
        component: &mut MovementState,
    ) where
        R: MovementRequests<W>,
    {
        self.record("start_charging");
        if let Some(requests) = self.requests.as_deref_mut() {
            requests.charge_completed(w, component);
        }
    }

    pub fn globals(&self) -> &'a MovementGlobals {
        self.globals
    }

    pub fn reference(&self) -> Option<&'a ReferencePoint> {
        self.reference
    }

    /// Empty for a chain built `without_markers`.
    pub fn markers(&self) -> &[String] {
        self.markers.as_deref().unwrap_or(&[])
    }

    pub fn mark(&mut self, name: &str) {
        self.record(name);
    }

    fn record(&mut self, name: &str) {
        if let Some(markers) = self.markers.as_mut() {
            markers.push(name.to_string());
        }
    }

    pub fn direction_init<W: GridEntities + ?Sized>(
        &mut self,
        component: &mut MovementState,
        w: &W,
        owner: EntityRef,
    ) {
        direction_initializer::direction_init(component, w, owner, self.grid.width);
        self.record("direction_init");
    }
}

impl<'a, N: NeighbourQuery, R> MovementChain<'a, N, R> {
    pub fn prepare_route<W, Q>(
        &mut self,
        component: &mut MovementState,
        w: &mut W,
        owner: EntityRef,
        queries: &mut Q,
    ) where
        W: GridEntities,
        Q: MovementQueries + ?Sized,
        R: MovementRequests<W>,
    {
        let (grid, globals, reference) = (self.grid, self.globals, self.reference);
        route_preparation::prepare_route(
            component, w, owner, grid, globals, reference, queries, self,
        );
    }

    pub fn follow<W, Q>(
        &mut self,
        component: &mut MovementState,
        w: &mut W,
        owner: EntityRef,
        queries: &mut Q,
    ) where
        W: GridEntities,
        Q: MovementQueries + ?Sized,
        R: MovementRequests<W>,
    {
        let (config, globals, grid) = (self.config, self.globals, self.grid);
        route_follower::follow(component, w, owner, config, globals, grid, queries, self);
    }

    /// Over the entities within the collision radius, capped at 500, of the point one facing
    /// vector ahead.
    pub fn avoidance<W, Q>(
        &mut self,
        component: &mut MovementState,
        w: &W,
        owner: EntityRef,
        queries: &mut Q,
    ) where
        W: GridEntities + ?Sized,
        Q: MovementQueries + ?Sized,
    {
        let o = w.grid(owner);
        let radius = o
            .collision_radius
            .min(avoidance_handler::QUERY_RADIUS_CLAMP);
        let near = self
            .neighbours
            .near(w, o.x + o.dir_x, o.y + o.dir_y, radius);
        avoidance_handler::avoidance(component, w, owner, &near, queries, self);
        self.neighbours.release(near);
    }

    pub fn push_pass<W, Q>(
        &mut self,
        component: &mut MovementState,
        w: &W,
        owner: EntityRef,
        queries: &mut Q,
    ) where
        W: GridEntities + ?Sized,
        Q: MovementQueries + ?Sized,
    {
        let o = w.grid(owner);
        let radius = o.collision_radius + push_pass::QUERY_MARGIN;
        let near = self.neighbours.near(w, o.x, o.y, radius);
        push_pass::push_pass(component, w, owner, &near, queries, self);
        self.neighbours.release(near);
    }

    pub fn aligned_static_neighbours<W: GridEntities + ?Sized>(
        &mut self,
        w: &W,
        owner: EntityRef,
        extras: i32,
    ) -> i32 {
        let o = w.grid(owner);
        let near = self
            .neighbours
            .near(w, o.x, o.y, aligned_static_check::QUERY_RADIUS);
        let answer = aligned_static_check::answer(w, owner, &near, extras);
        self.neighbours.release(near);
        answer
    }

    #[allow(clippy::too_many_arguments)]
    pub fn displace<W, Q>(
        &mut self,
        component: &mut MovementState,
        w: &mut W,
        owner: EntityRef,
        queries: &mut Q,
        target_x: i32,
        target_y: i32,
        budget: i32,
        update_facing: i32,
        attack_flag: i32,
    ) -> MovementOutcome
    where
        W: GridEntities + ?Sized,
        Q: MovementQueries + ?Sized,
        R: MovementRequests<W>,
    {
        let (grid, config, globals) = (self.grid, self.config, self.globals);
        displacement::displace(
            component,
            w,
            owner,
            grid,
            config,
            globals,
            queries,
            self,
            target_x,
            target_y,
            budget,
            update_facing,
            attack_flag,
        );
        let o = w.grid(owner);
        MovementOutcome {
            x: o.x,
            y: o.y,
            reached: component.waypoint_reached,
        }
    }
}
