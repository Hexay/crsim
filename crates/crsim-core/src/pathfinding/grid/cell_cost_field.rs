//! What one cell costs a unit to enter (a fixed chain: off-map, water, blocked, pathfinding state,
//! road, overlay maximum), and the row-major cost field the route search reads.

use super::cell_cost_lookup::CellCostLookup;
use super::cell_costs::CellCosts;
use super::cell_grid::CellGrid;
use super::tile_map::{BLOCKED_BIT, ROAD_ID_MASK, WATER_BIT};
use crate::pathfinding::grid_entity_state;

/// -1 outside the map. Water is tested before blocked, and the pathfinding states return before
/// the road rule, so roads give a pathfinding unit no discount.
#[allow(clippy::too_many_arguments)]
pub fn cell_cost(
    width: i32,
    height: i32,
    col: i32,
    row: i32,
    tile_bits: i32,
    costs: &CellCosts,
    entity_present: bool,
    water_permission: bool,
    alternate_water_permission: bool,
    state: i32,
    lane: i32,
    dynamic_active: bool,
    occlusion_cost: i32,
) -> i32 {
    if col < 0 || row < 0 || col >= width || row >= height {
        return -1;
    }
    if (tile_bits & WATER_BIT) != 0 {
        let may_enter_water = entity_present && (water_permission || alternate_water_permission);
        return if may_enter_water {
            costs.water_cost
        } else {
            costs.blocked_cost
        };
    }
    if (tile_bits & BLOCKED_BIT) != 0 {
        return costs.blocked_cost;
    }
    if entity_present && is_pathfinding_state(state) {
        return costs.default_cost;
    }
    let road_id = tile_bits & ROAD_ID_MASK;
    let cost = if road_id != 0 {
        if entity_present && lane == road_id {
            costs.matching_road_cost
        } else {
            costs.road_cost
        }
    } else {
        costs.default_cost
    };
    if dynamic_active {
        cost.max(occlusion_cost)
    } else {
        cost
    }
}

fn is_pathfinding_state(state: i32) -> bool {
    state == grid_entity_state::SPAWN_PATHFIND
        || state == grid_entity_state::INGAME_PATHFIND
        || state == grid_entity_state::ROUTE_FOLLOWING_ALTERNATE
}

/// A lookup reading the grid's tile map and overlay as they stand at each call.
pub fn cost_lookup<'a>(
    grid: &'a CellGrid,
    costs: &CellCosts,
    state: i32,
    lane: i32,
    water_permission: bool,
    alternate_water_permission: bool,
) -> impl CellCostLookup + 'a {
    GridCostLookup {
        grid,
        costs: *costs,
        state,
        lane,
        water_permission,
        alternate_water_permission,
    }
}

/// `cost_lookup`'s answer: a struct rather than a closure so the route search can inline it.
struct GridCostLookup<'a> {
    grid: &'a CellGrid,
    costs: CellCosts,
    state: i32,
    lane: i32,
    water_permission: bool,
    alternate_water_permission: bool,
}

impl CellCostLookup for GridCostLookup<'_> {
    #[inline]
    fn cost(&self, col: i32, row: i32) -> i32 {
        let grid = self.grid;
        let (width, height) = (grid.width, grid.height);
        let inside = col >= 0 && row >= 0 && col < width && row < height;
        let tile_bits = if inside { grid.tiles(col, row) } else { 0 };
        let occlusion_cost = if inside {
            grid.current[(row * width + col) as usize]
        } else {
            0
        };
        cell_cost(
            width,
            height,
            col,
            row,
            tile_bits,
            &self.costs,
            true,
            self.water_permission,
            self.alternate_water_permission,
            self.state,
            self.lane,
            grid.active != 0,
            occlusion_cost,
        )
    }
}

/// [`cost_field_into`] over a fresh field.
pub fn cost_field(
    grid: &CellGrid,
    costs: &CellCosts,
    state: i32,
    lane: i32,
    water_permission: bool,
    alternate_water_permission: bool,
) -> Vec<i32> {
    let mut field = vec![0; (grid.width * grid.height) as usize];
    cost_field_into(
        grid,
        costs,
        state,
        lane,
        water_permission,
        alternate_water_permission,
        &mut field,
    );
    field
}

/// Every entry of `field` overwritten. Panics on a field of the wrong size.
pub fn cost_field_into(
    grid: &CellGrid,
    costs: &CellCosts,
    state: i32,
    lane: i32,
    water_permission: bool,
    alternate_water_permission: bool,
    field: &mut [i32],
) {
    let lookup = cost_lookup(
        grid,
        costs,
        state,
        lane,
        water_permission,
        alternate_water_permission,
    );
    let width = grid.width;
    let cells = width * grid.height;
    if i64::try_from(field.len()).ok() != Some(i64::from(cells)) {
        panic!(
            "a cost field of {} entries for a grid of {cells}",
            field.len()
        );
    }
    for (i, entry) in field.iter_mut().enumerate() {
        let i = i as i32;
        *entry = lookup.cost(i % width, i / width);
    }
}
