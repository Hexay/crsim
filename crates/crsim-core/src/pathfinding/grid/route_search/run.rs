//! One search in progress over the buffers' per-cell work.

use super::open_set::OpenSet;
use super::work::{CLOSED, OPEN, UNVISITED, Work};
use super::{Buffers, heuristic, octile};
use crate::pathfinding::grid::cell_cost_lookup::CellCostLookup;
use crate::pathfinding::grid::route::Route;
use crate::pathfinding::grid::route_search_result::{
    NEW_NODES, PEAK_OPEN_NODES, REFRESHED_NODES, REOPENED_NODES, RouteSearchResult,
};

/// A given cost array, or one priced on demand from a lookup: a cell's price, read at most once per search.
pub(super) trait CostSource {
    fn price(&self, cell: usize, col: i32, row: i32) -> i32;
}

pub(super) struct Given<'a>(pub(super) &'a [i32]);

impl CostSource for Given<'_> {
    fn price(&self, cell: usize, _: i32, _: i32) -> i32 {
        self.0[cell]
    }
}

pub(super) struct Priced<'a, L: ?Sized>(pub(super) &'a L);

impl<L: CellCostLookup + ?Sized> CostSource for Priced<'_, L> {
    fn price(&self, _: usize, col: i32, row: i32) -> i32 {
        self.0.cost(col, row)
    }
}

pub(super) struct Run<'a, C: CostSource> {
    width: i32,
    height: i32,
    costs: C,
    goal: i32,
    start: i32,
    goal_col: i32,
    goal_row: i32,
    method: i32,
    weight: i32,
    accumulated_heuristic: bool,
    /// `heuristic` reduces to `octile` for these settings.
    octile: bool,
    refresh: bool,
    reopen: bool,
    work: &'a mut Work,
    counters: [i32; 4],
    heap: &'a mut OpenSet,
}

impl<'a, C: CostSource> Run<'a, C> {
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
        costs: C,
    ) -> Self {
        let cells = width * height;
        if width <= 0 || height <= 0 || i64::try_from(costs_len).ok() != Some(i64::from(cells)) {
            panic!("Cost array of {costs_len} does not match a {width}x{height} map");
        }
        if start < 0 || start >= cells || goal < 0 || goal >= cells {
            panic!("Start {start} or goal {goal} is off the map");
        }
        let Buffers { work, heap, .. } = buffers;
        work.begin(cells as usize);
        heap.clear();
        // The only fields read before this search writes them (a fresh search's cleared state).
        let s = &mut work.cells[start as usize];
        s.carried = 0;
        s.priority = 0;
        s.parent = -1;
        work.cells[goal as usize].parent = -1;
        Run {
            width,
            height,
            costs,
            start,
            goal,
            goal_col: goal % width,
            goal_row: goal / width,
            method,
            weight,
            accumulated_heuristic,
            octile: !accumulated_heuristic && (method == 1 || method == 2),
            refresh,
            reopen,
            work,
            counters: [0; 4],
            heap,
        }
    }

    pub(super) fn run(mut self, budget: i32) -> RouteSearchResult {
        let mut remaining = budget;
        // The start is expanded first and only then closed, so its own neighbours see it open.
        self.expand(self.start);
        self.work.set_state(self.start as usize, CLOSED);
        if self.heap.is_empty() {
            return RouteSearchResult {
                route: Route::of(&[self.start]),
                counters: self.counters,
                remaining_budget: remaining,
            };
        }
        while !self.heap.is_empty() {
            let node = self.heap.pop(&mut self.work.cells);
            self.work.set_state(node as usize, CLOSED);
            // The goal is expanded before the termination test, so it is always expanded once.
            self.expand(node);
            if remaining > 0 {
                remaining -= 1;
                if remaining == 0 {
                    break;
                }
            }
            if self.work.state(self.goal as usize) == CLOSED {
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
        let generation = self.work.generation;
        let cell = &mut self.work.cells[target];
        if cell.priced != generation {
            cell.cost = self.costs.price(target, next_col, next_row);
            cell.priced = generation;
        }
        cell.cost
    }

    /// Neighbours as (column step, row step, step factor), in the fixed examination order.
    fn expand(&mut self, node: i32) {
        let col = node % self.width;
        let row = node / self.width;
        let carried = self.work.cells[node as usize].carried;
        self.visit::<0, -1, 10>(node, col, row, carried);
        self.visit::<0, 1, 10>(node, col, row, carried);
        self.visit::<-1, 0, 10>(node, col, row, carried);
        self.visit::<1, 0, 10>(node, col, row, carried);
        self.visit::<-1, -1, 14>(node, col, row, carried);
        self.visit::<-1, 1, 14>(node, col, row, carried);
        self.visit::<1, 1, 14>(node, col, row, carried);
        self.visit::<1, -1, 14>(node, col, row, carried);
    }

    /// One neighbour of `node`, which is on the map, so only the stepped edges can be crossed.
    #[inline(always)]
    fn visit<const DC: i32, const DR: i32, const STEP: i32>(
        &mut self,
        node: i32,
        col: i32,
        row: i32,
        carried: i32,
    ) {
        if (DC < 0 && col == 0)
            || (DC > 0 && col + 1 >= self.width)
            || (DR < 0 && row == 0)
            || (DR > 0 && row + 1 >= self.height)
        {
            return;
        }
        let next_col = col + DC;
        let next_row = row + DR;
        let target = (next_row * self.width + next_col) as usize;
        let cost = self.cost_of(target, next_col, next_row);
        if cost == -1 {
            return;
        }
        let state = self.work.state(target);
        if state == CLOSED && !self.reopen {
            return;
        }
        if state == OPEN && !self.refresh {
            return;
        }
        let accumulated = carried + cost * STEP;
        let (dx, dy) = (self.goal_col - next_col, self.goal_row - next_row);
        let h = if self.octile {
            octile(dx, dy)
        } else {
            heuristic(dx, dy, self.method, self.accumulated_heuristic)
        };
        let estimate = accumulated + self.weight * h;
        let cell = &mut self.work.cells[target];
        if state != UNVISITED && estimate >= cell.priority {
            return;
        }
        cell.parent = node;
        cell.carried = if self.accumulated_heuristic {
            estimate
        } else {
            accumulated
        };
        cell.priority = estimate;
        if state == OPEN {
            self.heap
                .lower(&mut self.work.cells, target as i32, estimate);
            self.counters[REFRESHED_NODES] += 1;
        } else {
            self.work.set_state(target, OPEN);
            self.heap.add(&mut self.work.cells, target as i32, estimate);
            self.counters[if state == CLOSED {
                REOPENED_NODES
            } else {
                NEW_NODES
            }] += 1;
            self.counters[PEAK_OPEN_NODES] = self.counters[PEAK_OPEN_NODES].max(self.heap.size());
        }
    }

    /// Panics on a cycle of parents.
    fn build_route(&self) -> Route {
        let mut route = Route::new();
        let mut node = self.goal;
        let cells = &self.work.cells;
        while cells[node as usize].parent != -1 {
            route.add(node);
            node = cells[node as usize].parent;
            if route.size() as usize > cells.len() {
                panic!("Route search produced a cycle of parents");
            }
        }
        route
    }
}
