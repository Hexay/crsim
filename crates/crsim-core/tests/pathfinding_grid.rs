//! Pathfinding/grid: unit tests of RouteSearchHeap, RouteSearch, RouteSearchWrapper,
//! LaneAssignment and the tile map's road cells.

#[path = "pathfinding_grid/heap.rs"]
mod heap;
#[path = "pathfinding_grid/lanes.rs"]
mod lanes;
#[path = "pathfinding_grid/search.rs"]
mod search;
#[path = "pathfinding_grid/search_buffers.rs"]
mod search_buffers;
#[path = "pathfinding_grid/search_equiv.rs"]
mod search_equiv;
#[path = "pathfinding_grid/wrapper.rs"]
mod wrapper;

use std::sync::Arc;

use crsim_core::pathfinding::grid::cell_grid::CellGrid;
use crsim_core::pathfinding::grid::footprint_overlay;
use crsim_core::pathfinding::grid::tile_map::{CELL_UNITS, TileMap};
use crsim_core::pathfinding::grid_entities::{EntityRef, GridArena};
use crsim_core::pathfinding::grid_entity::GridEntity;

const ARENA_LENGTH_UNITS: i32 = 64 * CELL_UNITS;

/// The standard towers: six crown towers, side 0 first, king before princesses,
/// ids 1 to 6 in that order.
pub fn standard_towers() -> (GridArena, Vec<EntityRef>) {
    let mut arena = GridArena::default();
    let mut towers = Vec::new();
    for side in 0..2 {
        for (name, x, y, radius, king) in [
            ("KingTower", 9000, 3000, 1400, true),
            ("PrincessTowerLeft", 3500, 6500, 1000, false),
            ("PrincessTowerRight", 14500, 6500, 1000, false),
        ] {
            let id = i32::try_from(towers.len()).expect("six towers") + 1;
            towers.push(arena.push(GridEntity {
                id,
                name: format!("{name}_{side}"),
                side,
                x,
                y: if side == 0 { y } else { ARENA_LENGTH_UNITS - y },
                collision_radius: radius,
                crown_tower: true,
                king_candidate: i32::from(king),
                building: true,
                occludes: true,
                ..GridEntity::default()
            }));
        }
    }
    (arena, towers)
}

/// The standard 1v1 tile map's grid (building cost 100) with the towers' overlay built.
pub fn standard_grid() -> CellGrid {
    let mut grid = CellGrid::new(Arc::new(TileMap::standard_1v1().clone()), true, 100);
    let (arena, towers) = standard_towers();
    footprint_overlay::build_overlay(&mut grid, &towers, &arena);
    grid
}
