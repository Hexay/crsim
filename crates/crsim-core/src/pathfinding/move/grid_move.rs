//! Moves a position by an offset and clamps each axis at the edge of its starting cell when the
//! cell it would enter is off the grid or water the entity may not cross.

use super::grid_move_entity::GridMoveEntity;
use crate::pathfinding::grid::cell_grid::CellGrid;
use crate::pathfinding::grid::tile_map::CELL_UNITS;
use crate::pathfinding::grid_entity_state as states;
use crate::pathfinding::math::fixed_math;

/// `entity` is optional (`&view` or `None`): None means water never blocks the step.
pub fn grid_move<'e>(
    grid: &CellGrid,
    position: &mut [i32; 2],
    dx: i32,
    dy: i32,
    entity: impl Into<Option<&'e GridMoveEntity>>,
    flag: i32,
) {
    let entity = entity.into();
    let width = grid.width;
    let height = grid.height;
    let x = position[0];
    let y = position[1];
    let cell_x = fixed_math::div_or_zero(x, CELL_UNITS);
    let cell_y = fixed_math::div_or_zero(y, CELL_UNITS);
    let offset_x = x - cell_x * CELL_UNITS;
    let offset_y = y - cell_y * CELL_UNITS;
    position[0] = x + dx;
    position[1] = y + dy;

    let mut water_applies = flag & 1;
    if let Some(e) = entity
        && e.kind == GridMoveEntity::CHARACTER_TYPE
        && (flag & 1) == 0
    {
        water_applies = if e.state == states::DEPLOYING {
            if e.air { 0 } else { 1 }
        } else {
            0
        };
    }

    // The bounds tests are uneven on purpose (`width < cell_x` leaving downwards).
    if dx > 0 && offset_x + dx >= CELL_UNITS {
        let next_x = cell_x + 1;
        if next_x < 0
            || cell_y < 0
            || width <= next_x
            || height <= cell_y
            || tile_blocks(grid, entity, water_applies, next_x, cell_y)
        {
            position[0] = cell_x * CELL_UNITS + CELL_UNITS - 1;
        }
    } else if dx < 0 && offset_x + dx < 0 {
        let next_x = cell_x - 1;
        if next_x < 0
            || cell_y < 0
            || width < cell_x
            || height <= cell_y
            || tile_blocks(grid, entity, water_applies, next_x, cell_y)
        {
            position[0] = cell_x * CELL_UNITS;
        }
    }

    if dy > 0 && offset_y + dy >= CELL_UNITS {
        let next_y = cell_y + 1;
        if next_y < 0
            || cell_x < 0
            || width <= cell_x
            || height <= next_y
            || tile_blocks(grid, entity, water_applies, cell_x, next_y)
        {
            position[1] = cell_y * CELL_UNITS + CELL_UNITS - 1;
        }
    } else if dy < 0 && offset_y + dy < 0 {
        let next_y = cell_y - 1;
        if next_y < 0
            || cell_x < 0
            || width <= cell_x
            || height < cell_y
            || tile_blocks(grid, entity, water_applies, cell_x, next_y)
        {
            position[1] = cell_y * CELL_UNITS;
        }
    }
}

fn tile_blocks(
    grid: &CellGrid,
    entity: Option<&GridMoveEntity>,
    water_applies: i32,
    col: i32,
    row: i32,
) -> bool {
    if let Some(e) = entity
        && e.kind == GridMoveEntity::CHARACTER_TYPE
        && e.state == states::SPAWN_PATHFIND
    {
        if e.water_permission || water_applies == 0 {
            return false;
        }
        return (grid.water(col, row) & 1) != 0;
    }
    water_applies != 0 && (grid.water(col, row) & 1) != 0
}
