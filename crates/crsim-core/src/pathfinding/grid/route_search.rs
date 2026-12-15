//! The grid route search: weighted best-first over row-major cell costs, charging the entered
//! cell's weight times 10 (cardinal) or 14 (diagonal), neighbours in a fixed order.
//! split: route_search/run.rs holds the search loop, work.rs its per-cell
//! state, open_set.rs its heap.

mod open_set;
mod run;
mod work;

use super::cell_cost_lookup::CellCostLookup;
use super::route_search_result::RouteSearchResult;
use crate::pathfinding::math::fixed_math;
use open_set::OpenSet;
use run::{Given, Priced, Run};
use work::Work;

/// The working memory one search leaves for the next. Every search
/// starts a new generation of it, so a kept set answers as a fresh one does.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Buffers {
    work: Work,
    heap: OpenSet,
    cost_field: Option<Vec<i32>>,
}

impl Buffers {
    pub fn new() -> Self {
        Buffers::default()
    }

    /// The same array each time while the size stays the same; a new one is zeroed.
    pub fn cost_field(&mut self, cells: i32) -> &mut [i32] {
        let n = usize::try_from(cells).expect("a non-negative cell count");
        if self.cost_field.as_ref().is_none_or(|f| f.len() != n) {
            self.cost_field = Some(vec![0; n]);
        }
        self.cost_field.as_mut().expect("cost field just made")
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
        return octile(dx, dy);
    }
    panic!("Unknown heuristic method: {method}");
}

/// `heuristic` for methods 1 and 2 without the accumulated mode (the standard game's).
#[inline]
fn octile(dx: i32, dy: i32) -> i32 {
    let ax = dx.wrapping_abs();
    let ay = dy.wrapping_abs();
    10 * ax.max(ay) + 4 * ax.min(ay)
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
    Run::new(
        width,
        height,
        costs.len(),
        start,
        goal,
        method,
        weight,
        accumulated_heuristic,
        refresh,
        reopen,
        buffers,
        Given(costs),
    )
    .run(budget)
}

/// A search over a cost lookup: prices each cell from `lookup` the first
/// time the search reads it.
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
    let cells = usize::try_from(width * height).expect("a non-negative cell count");
    Run::new(
        width,
        height,
        cells,
        start,
        goal,
        method,
        weight,
        accumulated_heuristic,
        refresh,
        reopen,
        buffers,
        Priced(lookup),
    )
    .run(budget)
}
