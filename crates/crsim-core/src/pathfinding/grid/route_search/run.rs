//! One search in progress over the cleared working arrays.

use super::{Buffers, UNPRICED, heuristic};
use crate::pathfinding::grid::cell_cost_lookup::CellCostLookup;
use crate::pathfinding::grid::route::Route;
use crate::pathfinding::grid::route_search_heap::RouteSearchHeap;
use crate::pathfinding::grid::route_search_result::{
    NEW_NODES, PEAK_OPEN_NODES, REFRESHED_NODES, REOPENED_NODES, RouteSearchResult,
};

/// Column step, row step and step factor of each neighbour, in the order they are examined.
const NEIGHBOURS: [[i32; 3]; 8] = [
    [0, -1, 10],
    [0, 1, 10],
    [-1, 0, 10],
    [1, 0, 10],
    [-1, -1, 14],
    [-1, 1, 14],
    [1, 1, 14],
    [1, -1, 14],
];

const UNVISITED: i32 = 0;
const OPEN: i32 = 1;
const CLOSED: i32 = 2;

/// A given cost array, or one priced on demand from a lookup.
pub(super) enum Costs<'a> {
    Given(&'a [i32]),
    Priced(&'a mut [i32], &'a dyn CellCostLookup),
}

pub(super) struct Run<'a> {
    width: i32,
    height: i32,
    costs: Costs<'a>,
    goal: i32,
    start: i32,
    goal_col: i32,
    goal_row: i32,
    method: i32,
    weight: i32,
    accumulated_heuristic: bool,
    refresh: bool,
    reopen: bool,
    states: &'a mut [i32],
    parents: &'a mut [i32],
    carried: &'a mut [i32],
    priority: &'a mut [i32],
    counters: [i32; 4],
    heap: &'a mut RouteSearchHeap,
}

impl<'a> Run<'a> {
    /// Panics on a mismatched field or an off-map node.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        width: i32,
        height: i32,
        costs_len: usize,
        start: i32,
        goal: i32,
        method: i32,
        weight: i32,
        accumulated_heuristic: bool,
        refresh: bool,
        reopen: bool,
        buffers: &'a mut Buffers,
        costs: impl FnOnce(Option<&'a mut [i32]>) -> Costs<'a>,
    ) -> Self {
        let cells = width * height;
        if width <= 0 || height <= 0 || i64::try_from(costs_len).ok() != Some(i64::from(cells)) {
            panic!("Cost array of {costs_len} does not match a {width}x{height} map");
        }
        if start < 0 || start >= cells || goal < 0 || goal >= cells {
            panic!("Start {start} or goal {goal} is off the map");
        }
        buffers.prepare(cells);
        let Buffers {
            states,
            parents,
            carried,
            priority,
            heap,
            cost_field,
            ..
        } = buffers;
        parents[start as usize] = -1;
        parents[goal as usize] = -1;
        Run {
            width,
            height,
            costs: costs(cost_field.as_deref_mut()),
            start,
            goal,
            goal_col: goal % width,
            goal_row: goal / width,
            method,
            weight,
            accumulated_heuristic,
            refresh,
            reopen,
            states,
            parents,
            carried,
            priority,
            counters: [0; 4],
            heap,
        }
    }

    pub(super) fn run(mut self, budget: i32) -> RouteSearchResult {
        let mut remaining = budget;
        // The start is expanded first and only then closed, so its own neighbours see it open.
        self.expand(self.start);
        self.states[self.start as usize] = CLOSED;
        if self.heap.is_empty() {
            return RouteSearchResult {
                route: Route::of(&[self.start]),
                counters: self.counters,
                remaining_budget: remaining,
            };
        }
        while !self.heap.is_empty() {
            let node = self.heap.pop(self.priority);
            self.states[node as usize] = CLOSED;
            // The goal is expanded before the termination test, so it is always expanded once.
            self.expand(node);
            if remaining > 0 {
                remaining -= 1;
                if remaining == 0 {
                    break;
                }
            }
            if self.states[self.goal as usize] == CLOSED {
                break;
            }
        }
        RouteSearchResult {
            route: self.build_route(),
            counters: self.counters,
            remaining_budget: remaining,
        }
    }

    fn cost_of(&mut self, target: usize, next_col: i32, next_row: i32) -> i32 {
        match &mut self.costs {
            Costs::Given(costs) => costs[target],
            Costs::Priced(costs, lookup) => {
                let mut cost = costs[target];
                if cost == UNPRICED {
                    cost = lookup.cost(next_col, next_row);
                    costs[target] = cost;
                }
                cost
            }
        }
    }

    fn expand(&mut self, node: i32) {
        let col = node % self.width;
        let row = node / self.width;
        for neighbour in NEIGHBOURS {
            let next_col = col + neighbour[0];
            let next_row = row + neighbour[1];
            if next_col < 0 || next_col >= self.width || next_row < 0 || next_row >= self.height {
                continue;
            }
            let target = (next_row * self.width + next_col) as usize;
            let cost = self.cost_of(target, next_col, next_row);
            if cost == -1 {
                continue;
            }
            let state = self.states[target];
            if state == CLOSED && !self.reopen {
                continue;
            }
            if state == OPEN && !self.refresh {
                continue;
            }
            let accumulated = self.carried[node as usize] + cost * neighbour[2];
            let estimate = accumulated
                + self.weight
                    * heuristic(
                        self.goal_col - next_col,
                        self.goal_row - next_row,
                        self.method,
                        self.accumulated_heuristic,
                    );
            if state != UNVISITED && estimate >= self.priority[target] {
                continue;
            }
            self.parents[target] = node;
            self.carried[target] = if self.accumulated_heuristic {
                estimate
            } else {
                accumulated
            };
            self.priority[target] = estimate;
            let target = target as i32;
            if state == OPEN {
                let index = self.heap.index_of(target);
                self.heap.sift_up(self.priority, index);
                self.counters[REFRESHED_NODES] += 1;
            } else {
                self.states[target as usize] = OPEN;
                self.heap.add(self.priority, target);
                self.counters[if state == CLOSED {
                    REOPENED_NODES
                } else {
                    NEW_NODES
                }] += 1;
                self.counters[PEAK_OPEN_NODES] =
                    self.counters[PEAK_OPEN_NODES].max(self.heap.size());
            }
        }
    }

    /// Panics on a cycle of parents.
    fn build_route(&self) -> Route {
        let mut route = Route::new();
        let mut node = self.goal;
        while self.parents[node as usize] != -1 {
            route.add(node);
            node = self.parents[node as usize];
            if route.size() as usize > self.states.len() {
                panic!("Route search produced a cycle of parents");
            }
        }
        route
    }
}
