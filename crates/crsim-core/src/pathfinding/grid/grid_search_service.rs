//! One whole route query: the unit's cost lookup over the live grid, the wrapper's start check and
//! goal adjustment, then the search with the standard settings in the grid's own buffers.

use super::cell_cost_field;
use super::cell_costs::CellCosts;
use super::cell_grid::CellGrid;
use super::pathfinding_globals as globals;
use super::route::Route;
use super::route_search;
use super::route_search_result::RouteSearchResult;
use super::route_search_wrapper;

const UNLIMITED_BUDGET: i32 = 0;

/// The goal-first route, empty when there is none.
#[allow(clippy::too_many_arguments)]
pub fn route(
    grid: &mut CellGrid,
    costs: &CellCosts,
    state: i32,
    lane: i32,
    water_permission: bool,
    alternate_water_permission: bool,
    start_col: i32,
    start_row: i32,
    goal_col: i32,
    goal_row: i32,
    adjust: i32,
) -> Route {
    search(
        grid,
        costs,
        state,
        lane,
        water_permission,
        alternate_water_permission,
        start_col,
        start_row,
        goal_col,
        goal_row,
        adjust,
    )
    .route
}

/// When the wrapper gives up: an empty route, zeroed counters and the budget unspent.
#[allow(clippy::too_many_arguments)]
pub fn search(
    grid: &mut CellGrid,
    costs: &CellCosts,
    state: i32,
    lane: i32,
    water_permission: bool,
    alternate_water_permission: bool,
    start_col: i32,
    start_row: i32,
    goal_col: i32,
    goal_row: i32,
    adjust: i32,
) -> RouteSearchResult {
    // Taken out so the lookup can borrow the grid while the search writes the buffers.
    let mut buffers = std::mem::take(&mut grid.search_buffers);
    let result = search_in(
        grid,
        &mut buffers,
        costs,
        state,
        lane,
        water_permission,
        alternate_water_permission,
        [start_col, start_row, goal_col, goal_row],
        adjust,
    );
    grid.search_buffers = buffers;
    result
}

/// `search` in buffers of the caller's own, for a caller that holds the grid shared (the movement
/// queries); answers as `search` does, since every search clears the buffers it reads.
#[allow(clippy::too_many_arguments)]
pub fn search_with_buffers(
    grid: &CellGrid,
    buffers: &mut route_search::Buffers,
    costs: &CellCosts,
    state: i32,
    lane: i32,
    water_permission: bool,
    alternate_water_permission: bool,
    start_col: i32,
    start_row: i32,
    goal_col: i32,
    goal_row: i32,
    adjust: i32,
) -> RouteSearchResult {
    search_in(
        grid,
        buffers,
        costs,
        state,
        lane,
        water_permission,
        alternate_water_permission,
        [start_col, start_row, goal_col, goal_row],
        adjust,
    )
}

#[allow(clippy::too_many_arguments)]
fn search_in(
    grid: &CellGrid,
    buffers: &mut route_search::Buffers,
    costs: &CellCosts,
    state: i32,
    lane: i32,
    water_permission: bool,
    alternate_water_permission: bool,
    [start_col, start_row, goal_col, goal_row]: [i32; 4],
    adjust: i32,
) -> RouteSearchResult {
    let lookup = cell_cost_field::cost_lookup(
        grid,
        costs,
        state,
        lane,
        water_permission,
        alternate_water_permission,
    );
    let Some(nodes) = route_search_wrapper::search_wrapper(
        grid.width,
        grid.height,
        &lookup,
        start_col,
        start_row,
        goal_col,
        goal_row,
        adjust,
    ) else {
        return RouteSearchResult {
            route: Route::new(),
            counters: [0; 4],
            remaining_budget: UNLIMITED_BUDGET,
        };
    };
    route_search::search_with_lookup(
        grid.width,
        grid.height,
        &lookup,
        nodes.start_node,
        nodes.goal_node,
        globals::PATHFINDING_HEURISTIC_METHOD,
        globals::PATHFINDING_DEFAULTHEURISTIC_COST,
        !globals::NEW_PATHFINDING_CODE,
        globals::PATHFINDING_REFRESH_OPENNODES,
        globals::PATHFINDING_REOPEN_CLOSEDNODES,
        UNLIMITED_BUDGET,
        buffers,
    )
}
