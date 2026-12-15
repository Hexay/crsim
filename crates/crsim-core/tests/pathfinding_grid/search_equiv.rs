//! The route search (generation-marked cells, slot-tracked open set) answers exactly as
//! the straightforward search it replaced, kept below as `reference`, over random maps, settings,
//! budgets and kept buffers of changing sizes, for given fields and on-demand pricing alike.

use std::cell::RefCell;

use crsim_core::pathfinding::grid::route::Route;
use crsim_core::pathfinding::grid::route_search::{self, Buffers, heuristic};
use crsim_core::pathfinding::grid::route_search_heap::RouteSearchHeap;
use crsim_core::pathfinding::grid::route_search_result::RouteSearchResult;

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

/// The replaced `Run`: fresh zeroed arrays and `RouteSearchHeap` (`index_of` scan included).
#[allow(clippy::too_many_arguments)]
fn reference(
    width: i32,
    height: i32,
    costs: &[i32],
    start: i32,
    goal: i32,
    method: i32,
    weight: i32,
    acc: bool,
    refresh: bool,
    reopen: bool,
    budget: i32,
) -> RouteSearchResult {
    let n = (width * height) as usize;
    let (mut states, mut parents, mut carried, mut priority) =
        (vec![0; n], vec![0; n], vec![0; n], vec![0; n]);
    let mut heap = RouteSearchHeap::new(16);
    let mut counters = [0i32; 4];
    parents[start as usize] = -1;
    parents[goal as usize] = -1;
    let (gc, gr) = (goal % width, goal / width);
    let expand = |node: i32,
                  states: &mut Vec<i32>,
                  parents: &mut Vec<i32>,
                  carried: &mut Vec<i32>,
                  priority: &mut Vec<i32>,
                  heap: &mut RouteSearchHeap,
                  counters: &mut [i32; 4]| {
        let (col, row) = (node % width, node / width);
        for [dc, dr, f] in NEIGHBOURS {
            let (nc, nr) = (col + dc, row + dr);
            if nc < 0 || nc >= width || nr < 0 || nr >= height {
                continue;
            }
            let t = (nr * width + nc) as usize;
            let cost = costs[t];
            if cost == -1 {
                continue;
            }
            let state = states[t];
            if (state == 2 && !reopen) || (state == 1 && !refresh) {
                continue;
            }
            let accumulated = carried[node as usize] + cost * f;
            let estimate = accumulated + weight * heuristic(gc - nc, gr - nr, method, acc);
            if state != 0 && estimate >= priority[t] {
                continue;
            }
            parents[t] = node;
            carried[t] = if acc { estimate } else { accumulated };
            priority[t] = estimate;
            if state == 1 {
                let index = heap.index_of(t as i32);
                heap.sift_up(priority, index);
                counters[1] += 1;
            } else {
                states[t] = 1;
                heap.add(priority, t as i32);
                counters[if state == 2 { 2 } else { 0 }] += 1;
                counters[3] = counters[3].max(heap.size());
            }
        }
    };
    let mut remaining = budget;
    let (s, p, c, q) = (&mut states, &mut parents, &mut carried, &mut priority);
    expand(start, s, p, c, q, &mut heap, &mut counters);
    s[start as usize] = 2;
    if heap.is_empty() {
        return RouteSearchResult {
            route: Route::of(&[start]),
            counters,
            remaining_budget: remaining,
        };
    }
    while !heap.is_empty() {
        let node = heap.pop(q);
        s[node as usize] = 2;
        expand(node, s, p, c, q, &mut heap, &mut counters);
        if remaining > 0 {
            remaining -= 1;
            if remaining == 0 {
                break;
            }
        }
        if s[goal as usize] == 2 {
            break;
        }
    }
    let mut route = Route::new();
    let mut node = goal;
    while parents[node as usize] != -1 {
        route.add(node);
        node = parents[node as usize];
        assert!(route.size() as usize <= n, "cycle");
    }
    RouteSearchResult {
        route,
        counters,
        remaining_budget: remaining,
    }
}

struct Rng(u64);

impl Rng {
    fn next(&mut self, bound: i32) -> i32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % bound as u64) as i32
    }
}

fn same(actual: &RouteSearchResult, expected: &RouteSearchResult, case: usize) {
    assert_eq!(
        actual.route.to_array(),
        expected.route.to_array(),
        "case {case}"
    );
    assert_eq!(
        actual.route.capacity(),
        expected.route.capacity(),
        "case {case}"
    );
    assert_eq!(actual.counters, expected.counters, "case {case}");
    assert_eq!(
        actual.remaining_budget, expected.remaining_budget,
        "case {case}"
    );
}

#[test]
fn kept_buffers_answer_as_the_reference_search_over_random_maps() {
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    let (mut given_buffers, mut priced_buffers) = (Buffers::new(), Buffers::new());
    for case in 0..4000 {
        let (width, height) = if case % 10 == 0 {
            (36, 64)
        } else {
            (1 + rng.next(14), 1 + rng.next(14))
        };
        let n = width * height;
        let rejects = rng.next(4);
        let spread = [3, 10, 60][rng.next(3) as usize];
        let costs: Vec<i32> = (0..n)
            .map(|_| {
                if rng.next(10) < rejects {
                    -1
                } else {
                    rng.next(spread)
                }
            })
            .collect();
        let (start, goal) = (rng.next(n), rng.next(n));
        let method = rng.next(4);
        let weight = rng.next(7);
        let acc = rng.next(4) == 0;
        let (refresh, reopen) = (rng.next(4) != 0, rng.next(3) == 0);
        let budget = if rng.next(3) == 0 { rng.next(20) } else { 0 };
        let expected = reference(
            width, height, &costs, start, goal, method, weight, acc, refresh, reopen, budget,
        );
        let given = route_search::search_with_buffers(
            width,
            height,
            &costs,
            start,
            goal,
            method,
            weight,
            acc,
            refresh,
            reopen,
            budget,
            &mut given_buffers,
        );
        same(&given, &expected, case);
        let asked = RefCell::new(vec![0; n as usize]);
        let lookup = |col: i32, row: i32| {
            let i = (row * width + col) as usize;
            asked.borrow_mut()[i] += 1;
            costs[i]
        };
        let priced = route_search::search_with_lookup(
            width,
            height,
            &lookup,
            start,
            goal,
            method,
            weight,
            acc,
            refresh,
            reopen,
            budget,
            &mut priced_buffers,
        );
        same(&priced, &expected, case);
        assert!(
            asked.borrow().iter().all(|&k| k <= 1),
            "case {case}: a cell priced twice"
        );
    }
}
