//! Working memory the step reuses across calls instead of allocating per call.

use crate::pathfinding::grid::route_search::Buffers;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::index_neighbour_query::NeighbourSpare;

#[derive(Default)]
pub struct Scratch {
    /// The movement chains' route-search buffers (see `grid_search_service::search_with_buffers`);
    /// an `Option` because `Buffers::default` allocates, so `mem::take` would.
    pub search: Option<Buffers>,
    /// `NeighbourStates`' storage; each snapshot clears it first.
    pub neighbours: Vec<(EntityRef, i32, bool)>,
    /// The movement chains' `IndexNeighbourQuery` storage; each query clears what it takes.
    pub neighbour_lists: NeighbourSpare,
}

impl Clone for Scratch {
    /// A fork starts empty: every user clears what it reads, so fresh storage answers the same.
    fn clone(&self) -> Self {
        Scratch::default()
    }
}
