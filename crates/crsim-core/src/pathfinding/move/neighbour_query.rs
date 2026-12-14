//! "Which entities are near this point" for the push pass and the avoidance handler: the plain
//! circle test, in index order, possibly including the asker. Answers are handed back.

use crate::pathfinding::grid_entities::{EntityRef, GridEntities};

pub trait NeighbourQuery {
    /// `w` because the spatial index reads positions from the arena the pass holds.
    fn near<W: GridEntities + ?Sized>(&mut self, w: &W, x: i32, y: i32, radius: i32)
        -> Vec<EntityRef>;

    fn release(&mut self, _result: Vec<EntityRef>) {}
}

/// `NeighbourQuery.fixed(list)`: the same answer whatever is asked.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FixedNeighbourQuery(pub Vec<EntityRef>);

impl NeighbourQuery for FixedNeighbourQuery {
    fn near<W: GridEntities + ?Sized>(
        &mut self,
        _w: &W,
        _x: i32,
        _y: i32,
        _radius: i32,
    ) -> Vec<EntityRef> {
        self.0.clone()
    }
}

pub const NONE: FixedNeighbourQuery = FixedNeighbourQuery(Vec::new());

pub fn fixed(entities: Vec<EntityRef>) -> FixedNeighbourQuery {
    FixedNeighbourQuery(entities)
}
