//! What one route search produced: the goal-first route, four counters and the budget left.

use super::route::Route;

pub const NEW_NODES: usize = 0;
pub const REFRESHED_NODES: usize = 1;
pub const REOPENED_NODES: usize = 2;
pub const PEAK_OPEN_NODES: usize = 3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteSearchResult {
    pub route: Route,
    pub counters: [i32; 4],
    pub remaining_budget: i32,
}
