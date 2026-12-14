//! RouteSearchTest: kept buffers and on-demand pricing answer as fresh buffers and a whole field.

use std::cell::{Cell, RefCell};

use super::search::{TIE_FIELD, standard_search, tie_search};
use crsim_core::pathfinding::grid::cell_cost_field;
use crsim_core::pathfinding::grid::cell_cost_lookup::CellCostLookup;
use crsim_core::pathfinding::grid::cell_costs::CellCosts;
use crsim_core::pathfinding::grid::pathfinding_globals as globals;
use crsim_core::pathfinding::grid::route_search::{self, Buffers};
use crsim_core::pathfinding::grid::route_search_result::RouteSearchResult;
use crsim_core::pathfinding::grid_entity_state::MOVING;

/// Refresh, reopen and budget of each run; a budget cut leaves open nodes and visited cells behind.
const RUNS: [[i32; 3]; 5] = [[0, 0, 3], [1, 0, 0], [1, 1, 0], [0, 1, 2], [1, 0, 0]];
const TRIPS: [[i32; 2]; 3] = [
    [20 * 36 + 7, 48 * 36 + 6],
    [48 * 36 + 6, 20 * 36 + 7],
    [20 * 36 + 28, 48 * 36 + 29],
];

fn assert_same_answer(actual: &RouteSearchResult, expected: &RouteSearchResult) {
    assert_eq!(actual.route.to_array(), expected.route.to_array());
    assert_eq!(actual.counters, expected.counters);
    assert_eq!(actual.remaining_budget, expected.remaining_budget);
}

#[test]
fn a_search_in_kept_buffers_answers_as_one_in_fresh_buffers() {
    let mut buffers = Buffers::new();
    for [refresh, reopen, budget] in RUNS {
        let (refresh, reopen) = (refresh == 1, reopen == 1);
        let kept = route_search::search_with_buffers(
            4,
            6,
            &TIE_FIELD,
            0,
            23,
            1,
            5,
            false,
            refresh,
            reopen,
            budget,
            &mut buffers,
        );
        assert_same_answer(&kept, &tie_search(refresh, reopen, budget));
    }

    let grid = super::standard_grid();
    let costs = CellCosts::standard();
    for [start, goal] in TRIPS {
        let fresh = cell_cost_field::cost_field(&grid, &costs, MOVING, 1, false, false);
        let kept_field = buffers.cost_field(36 * 64);
        cell_cost_field::cost_field_into(&grid, &costs, MOVING, 1, false, false, kept_field);
        assert_eq!(kept_field, fresh.as_slice());
        // The reference passes the buffers' own array as the field; a given field is never written, so a
        // copy answers the same and satisfies the borrow checker.
        let kept_field = kept_field.to_vec();
        assert_same_answer(
            &standard_search(&kept_field, start, goal, &mut buffers),
            &standard_search(&fresh, start, goal, &mut Buffers::new()),
        );
    }
}

#[test]
fn a_search_pricing_cells_on_demand_answers_as_one_over_the_whole_field() {
    let mut buffers = Buffers::new();
    for [refresh, reopen, budget] in RUNS {
        let (refresh, reopen) = (refresh == 1, reopen == 1);
        let asked = RefCell::new([0i32; 24]);
        let lookup = |col: i32, row: i32| {
            let i = (row * 4 + col) as usize;
            asked.borrow_mut()[i] += 1;
            TIE_FIELD[i]
        };
        let priced = route_search::search_with_lookup(
            4,
            6,
            &lookup,
            0,
            23,
            1,
            5,
            false,
            refresh,
            reopen,
            budget,
            &mut buffers,
        );
        assert_same_answer(&priced, &tie_search(refresh, reopen, budget));
        assert!(asked.borrow().iter().all(|&n| n <= 1));
    }

    let grid = super::standard_grid();
    let costs = CellCosts::standard();
    let field = cell_cost_field::cost_field(&grid, &costs, MOVING, 1, false, false);
    let live = cell_cost_field::cost_lookup(&grid, &costs, MOVING, 1, false, false);
    for [start, goal] in TRIPS {
        standard_search(&vec![0; 36 * 64], goal, start, &mut buffers);
        let priced = Cell::new(0);
        let counting = |col: i32, row: i32| {
            priced.set(priced.get() + 1);
            live.cost(col, row)
        };
        let on_demand = route_search::search_with_lookup(
            36,
            64,
            &counting,
            start,
            goal,
            globals::PATHFINDING_HEURISTIC_METHOD,
            globals::PATHFINDING_DEFAULTHEURISTIC_COST,
            !globals::NEW_PATHFINDING_CODE,
            globals::PATHFINDING_REFRESH_OPENNODES,
            globals::PATHFINDING_REOPEN_CLOSEDNODES,
            0,
            &mut buffers,
        );
        assert_same_answer(
            &on_demand,
            &standard_search(&field, start, goal, &mut Buffers::new()),
        );
        assert!(priced.get() > 0 && priced.get() < 36 * 64);
    }
}
