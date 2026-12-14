//! The neighbour answers of the push pass and the avoidance handler from this tick's spatial
//! index: the plain circle test, asker included, each answer handed back to the index's pool.
//! A released answer's storage is kept for the next query (`spare`).

use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::grid_movement_queries::ArenaRef;
use crate::pathfinding::index::spatial_index::SpatialIndex;
use crate::pathfinding::index::spatial_query::SpatialQuery;
use crate::pathfinding::r#move::neighbour_query::NeighbourQuery;

#[derive(Clone, Debug)]
pub struct IndexNeighbourQuery<'a> {
    index: &'a SpatialIndex,
    /// Per answer not yet released, whether the index lent it. Gotcha: the shared empty answer
    /// is not distinguishable by value; the passes release in LIFO order, so a stack tracks it.
    lent: Vec<bool>,
    spare: Vec<Vec<EntityRef>>,
}

impl<'a> IndexNeighbourQuery<'a> {
    pub fn new(index: &'a SpatialIndex) -> Self {
        IndexNeighbourQuery::with_spare(index, Vec::new())
    }

    /// Answers into `spare`'s lists first, which `into_spare` hands back.
    pub fn with_spare(index: &'a SpatialIndex, spare: Vec<Vec<EntityRef>>) -> Self {
        IndexNeighbourQuery {
            index,
            lent: Vec::new(),
            spare,
        }
    }

    pub fn into_spare(self) -> Vec<Vec<EntityRef>> {
        self.spare
    }
}

impl NeighbourQuery for IndexNeighbourQuery<'_> {
    fn near<W: GridEntities + ?Sized>(
        &mut self,
        w: &W,
        x: i32,
        y: i32,
        radius: i32,
    ) -> Vec<EntityRef> {
        let mut result = self.spare.pop().unwrap_or_default();
        let lent = self.index.query_into(
            &ArenaRef(w),
            SpatialQuery::new(x, y, radius, 0, false, false, 0, -1),
            &mut result,
        );
        self.lent.push(lent);
        result
    }

    fn release(&mut self, result: Vec<EntityRef>) {
        if self.lent.pop().expect("a release follows its query") {
            self.index.release(Some(&result));
        }
        self.spare.push(result);
    }
}
