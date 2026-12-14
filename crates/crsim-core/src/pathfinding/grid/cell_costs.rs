//! The six per-cell weights the route search charges, in published order.

use super::pathfinding_globals as globals;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CellCosts {
    pub water_cost: i32,
    /// Not a rejection: a blocked cell is crossable at twenty times an ordinary one.
    pub blocked_cost: i32,
    pub building_cost: i32,
    pub default_cost: i32,
    pub road_cost: i32,
    pub matching_road_cost: i32,
}

impl CellCosts {
    pub fn standard() -> Self {
        CellCosts {
            water_cost: globals::PATHFINDING_WATER_COST,
            blocked_cost: globals::PATHFINDING_BLOCKED_COST,
            building_cost: globals::PATHFINDING_BUILDING_COST,
            default_cost: globals::PATHFINDING_DEFAULT_COST,
            road_cost: globals::PATHFINDING_ROAD_COST,
            matching_road_cost: globals::PATHFINDING_MATCHINGROAD_COST,
        }
    }
}
