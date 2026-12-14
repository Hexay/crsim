//! The grid route search: weighted best-first over row-major cell costs, charging the entered
//! cell's weight times 10 (cardinal) or 14 (diagonal), neighbours in a fixed order.
//! split: route_search/run.rs holds the search loop.

mod run;

use super::cell_cost_lookup::CellCostLookup;
use super::route_search_heap::RouteSearchHeap;
use super::route_search_result::RouteSearchResult;
use crate::pathfinding::math::fixed_math;
use run::{Costs, Run};

/// The cost-array entry of a cell an on-demand search has not priced yet: never a real cost.
const UNPRICED: i32 = i32::MIN;

/// The working arrays one search leaves for the next. Every search
/// clears what it reads first, so a kept set answers as a fresh one does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Buffers {
    cells: i32,
    states: Vec<i32>,
    parents: Vec<i32>,
    carried: Vec<i32>,
    priority: Vec<i32>,
    heap: RouteSearchHeap,
    cost_field: Option<Vec<i32>>,
}

impl Default for Buffers {
    fn default() -> Self {
        Buffers {
            cells: -1,
            states: Vec::new(),
            parents: Vec::new(),
            carried: Vec::new(),
            priority: Vec::new(),
            heap: RouteSearchHeap::new(16),
            cost_field: None,
        }
    }
}

impl Buffers {
    pub fn new() -> Self {
        Buffers::default()
    }

    fn prepare(&mut self, cells: i32) {
        if self.cells != cells {
            let n = cells as usize;
            self.cells = cells;
            self.states = vec![0; n];
            self.parents = vec![0; n];
            self.carried = vec![0; n];
            self.priority = vec![0; n];
            self.heap = RouteSearchHeap::new(16);
            return;
        }
        self.states.fill(0);
        self.parents.fill(0);
        self.carried.fill(0);
        self.priority.fill(0);
        self.heap.clear();
    }

    /// The same array each time while the size stays the same; a new one is zeroed.
    pub fn cost_field(&mut self, cells: i32) -> &mut [i32] {
        let n = usize::try_from(cells).expect("a non-negative cell count");
        if self.cost_field.as_ref().is_none_or(|f| f.len() != n) {
            self.cost_field = Some(vec![0; n]);
        }
        self.cost_field.as_mut().expect("cost field just made")
    }

    fn unpriced_cost_field(&mut self, cells: i32) {
        self.cost_field(cells).fill(UNPRICED);
    }
}

/// Panics for a method outside 0 to 3.
pub fn heuristic(dx: i32, dy: i32, method: i32, accumulated_heuristic: bool) -> i32 {
    if method == 3 && !accumulated_heuristic {
        return 10 * fixed_math::isqrt(dx * dx + dy * dy);
    }
    let ax = dx.wrapping_abs();
    let ay = dy.wrapping_abs();
    if accumulated_heuristic || method == 0 {
        return 10 * ax.max(ay);
    }
    if method == 1 || method == 2 {
        return 10 * ax.max(ay) + 4 * ax.min(ay);
    }
    panic!("Unknown heuristic method: {method}");
}

/// [`search_with_buffers`] over a fresh set of buffers.
#[allow(clippy::too_many_arguments)]
pub fn search(
    width: i32,
    height: i32,
    costs: &[i32],
    start: i32,
    goal: i32,
    method: i32,
    weight: i32,
    accumulated_heuristic: bool,
    refresh: bool,
    reopen: bool,
    budget: i32,
) -> RouteSearchResult {
    search_with_buffers(
        width,
        height,
        costs,
        start,
        goal,
        method,
        weight,
        accumulated_heuristic,
        refresh,
        reopen,
        budget,
        &mut Buffers::new(),
    )
}

/// A search over a given cost field. `costs` cannot be the buffers' own cost field (the borrow
/// forbids it); copy it out first, the search never writes a given field.
#[allow(clippy::too_many_arguments)]
pub fn search_with_buffers(
    width: i32,
    height: i32,
    costs: &[i32],
    start: i32,
    goal: i32,
    method: i32,
    weight: i32,
    accumulated_heuristic: bool,
    refresh: bool,
    reopen: bool,
    budget: i32,
    buffers: &mut Buffers,
) -> RouteSearchResult {
    let costs_len = costs.len();
    Run::new(
        width,
        height,
        costs_len,
        start,
        goal,
        method,
        weight,
        accumulated_heuristic,
        refresh,
        reopen,
        buffers,
        |_| Costs::Given(costs),
    )
    .run(budget)
}

/// A search over a cost lookup: prices each cell from `lookup` the first
/// time the search reads it, into the buffers' cost field.
#[allow(clippy::too_many_arguments)]
pub fn search_with_lookup(
    width: i32,
    height: i32,
    lookup: &impl CellCostLookup,
    start: i32,
    goal: i32,
    method: i32,
    weight: i32,
    accumulated_heuristic: bool,
    refresh: bool,
    reopen: bool,
    budget: i32,
    buffers: &mut Buffers,
) -> RouteSearchResult {
    buffers.unpriced_cost_field(width * height);
    let costs_len = buffers.cost_field.as_ref().map_or(0, Vec::len);
    Run::new(
        width,
        height,
        costs_len,
        start,
        goal,
        method,
        weight,
        accumulated_heuristic,
        refresh,
        reopen,
        buffers,
        |field| Costs::Priced(field.expect("unpriced field made above"), lookup),
    )
    .run(budget)
}
