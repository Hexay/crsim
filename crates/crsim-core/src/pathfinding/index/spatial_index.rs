//! The per-tick bucket index of 1024-unit buckets, entry `width * cy + cx`, holding slots in
//! insertion order. Split: the five queries are in `spatial_index/queries.rs`.
//! The buckets are copy-on-write (`share` is a refcount, a write copies them
//! if shared) and the result-list pool is a separate counter; see `ResultListPool`.
//!
//! Gotcha (marks): every query allocates its own cleared seen-mark words, so a query run from within
//! another's filter starts fresh; queries take `&self` so a filter may run a nested query.

mod first_met;
mod marks;
mod pool;
mod queries;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use marks::Marks;

pub use pool::ResultListPool;

use crate::pathfinding::grid_entities::{EntityRef, GridEntities};

use super::shape_tests;
use super::spatial_query::SpatialQuery;

pub const BUCKET_UNITS: i32 = 1024;
pub const BUCKET_SHIFT: i32 = 10;
pub const RESULT_LIST_POOL_SIZE: i32 = 10;
pub const MOVING_ENTITY_MARGIN: i32 = 250;
pub const NEUTRAL_SIDE: i32 = 100;

/// `SpatialIndex.Dimensions`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dimensions {
    pub wide: i32,
    pub high: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpatialIndex {
    cells: Arc<IndexCells>,
    free_result_lists: ResultListPool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct IndexCells {
    width: i32,
    high: i32,
    /// The first `bucket_sizes[entry]` of each are in use.
    buckets: Vec<Vec<i32>>,
    bucket_sizes: Vec<i32>,
    /// By slot; its length is the entity count.
    entities: Vec<EntityRef>,
    /// `filled_count` of them in use.
    filled: Vec<i32>,
    filled_count: i32,
    /// One word per bucket column: bit `cy` set while bucket `(cx, cy)` holds an entity.
    occupied: Vec<i64>,
    populated: bool,
    /// Per slot, its buckets cut to the index: first and last column, first and last row (see first_met.rs).
    spans: Vec<[i32; 4]>,
    /// A slot was inserted twice since the last clear, so its buckets no longer list it in slot order.
    reinserted: bool,
}

impl SpatialIndex {
    pub fn new(cells_wide: i32, cells_high: i32) -> Self {
        let dimensions = Self::dimensions(cells_wide, cells_high);
        let width = dimensions.wide;
        let high = dimensions.high;
        if high > 64 {
            panic!("an arena of {high} bucket rows; the index keeps at most 64");
        }
        let entries = (width * high) as usize;
        let cells = IndexCells {
            width,
            high,
            buckets: vec![Vec::new(); entries],
            bucket_sizes: vec![0; entries],
            entities: Vec::with_capacity(16),
            filled: vec![0; entries],
            filled_count: 0,
            occupied: vec![0; width as usize],
            populated: false,
            spans: Vec::with_capacity(16),
            reinserted: false,
        };
        SpatialIndex { cells: Arc::new(cells), free_result_lists: ResultListPool::new(RESULT_LIST_POOL_SIZE) }
    }

    /// The same index, pool included, for a visit that reads it while it holds `&mut` the world.
    /// `clone()` (a fork) copies the pool instead.
    pub fn share(&self) -> SpatialIndex {
        SpatialIndex { cells: Arc::clone(&self.cells), free_result_lists: self.free_result_lists.share() }
    }

    pub fn dimensions(cells_wide: i32, cells_high: i32) -> Dimensions {
        Dimensions {
            wide: (cells_wide * 500 + BUCKET_UNITS - 1) >> BUCKET_SHIFT,
            high: (cells_high * 500 + BUCKET_UNITS - 1) >> BUCKET_SHIFT,
        }
    }

    /// A neutral entity forms team 2, everything else team `side & 1`.
    pub fn team(w: &impl GridEntities, entity: EntityRef) -> i32 {
        let side = w.grid(entity).side;
        if side == NEUTRAL_SIDE { 2 } else { side & 1 }
    }

    pub fn width(&self) -> i32 {
        self.cells.width
    }

    pub fn high(&self) -> i32 {
        self.cells.high
    }

    pub fn populated(&self) -> bool {
        self.cells.populated
    }

    /// The indexed entities by slot, in insertion order.
    pub fn entities(&self) -> &[EntityRef] {
        &self.cells.entities
    }

    /// An entity put in again before a clear keeps its slot.
    pub fn insert(&mut self, w: &impl GridEntities, entity: EntityRef) {
        Arc::make_mut(&mut self.cells).insert(w, entity);
    }

    /// Empties only the buckets an insert filled; every slot is free again.
    pub fn clear(&mut self) {
        Arc::make_mut(&mut self.cells).clear();
    }

    pub fn rebuild(&mut self, w: &impl GridEntities, entities: &[EntityRef]) {
        let cells = Arc::make_mut(&mut self.cells);
        cells.clear();
        for &entity in entities {
            cells.insert(w, entity);
        }
    }

    /// A present list returns one to the pool.
    pub fn release(&self, result: Option<&[EntityRef]>) {
        if result.is_some() {
            self.free_result_lists.add(1);
        }
    }

    /// Takes a result list from the pool; false when none is free.
    fn take_result_list(&self) -> bool {
        if self.free_result_lists.get() <= 0 {
            return false;
        }
        self.free_result_lists.add(-1);
        true
    }

    /// The bits of rows `y_low..=y_high` cut to the arena; 0 when none is on it.
    fn row_range(&self, y_low: i32, y_high: i32) -> i64 {
        let low = y_low.max(0);
        let high_row = y_high.min(self.cells.high - 1);
        if low > high_row {
            return 0;
        }
        (((-1i64) as u64 >> (63 - (high_row - low))) as i64).wrapping_shl(low as u32)
    }

    /// Cleared words, one bit a slot, for one query (see the header's marks gotcha).
    fn take_marks(&self) -> Marks {
        Marks::cleared(((self.cells.entities.len() as i32 + 63) as u32 >> 6) as usize)
    }

    fn marked(seen: &[i64], slot: i32) -> bool {
        (seen[(slot as u32 >> 6) as usize] & 1i64.wrapping_shl(slot as u32)) != 0
    }

    fn mark(seen: &mut [i64], slot: i32) {
        seen[(slot as u32 >> 6) as usize] |= 1i64.wrapping_shl(slot as u32);
    }

    fn accepts(w: &impl GridEntities, entity: EntityRef, query: &SpatialQuery) -> bool {
        if query.half_height != 0 {
            if query.building_aware && w.grid(entity).building {
                return shape_tests::box_overlap(
                    w,
                    entity,
                    query.x,
                    query.y,
                    query.radius,
                    query.half_height,
                );
            }
            return shape_tests::within_box(
                w,
                entity,
                query.x - query.radius,
                query.y - query.half_height,
                2 * query.radius,
                2 * query.half_height,
            );
        }
        if query.building_aware {
            return shape_tests::within_circle_shape(w, entity, query.x, query.y, query.radius);
        }
        shape_tests::within_circle(w, entity, query.x, query.y, query.radius)
    }

    /// Scans from the back, so a crown tower nearer the front ends up after one nearer the back.
    fn move_kings_last(w: &impl GridEntities, result: &mut Vec<EntityRef>) {
        for i in (0..result.len()).rev() {
            let entity = result[i];
            if w.grid(entity).crown_tower {
                result.remove(i);
                result.push(entity);
            }
        }
    }
}

impl IndexCells {
    fn insert(&mut self, w: &impl GridEntities, entity: EntityRef) {
        let e = w.grid(entity);
        let radius = e.collision_radius;
        if radius < 1 {
            return;
        }
        let margin = if e.movement_active {
            radius + MOVING_ENTITY_MARGIN
        } else {
            radius
        };
        let x_low = (e.x - margin) >> BUCKET_SHIFT;
        let x_high = (e.x + margin) >> BUCKET_SHIFT;
        let y_low = (e.y - margin) >> BUCKET_SHIFT;
        let y_high = (e.y + margin) >> BUCKET_SHIFT;
        let span = [x_low.max(0), x_high.min(self.width - 1), y_low.max(0), y_high.min(self.high - 1)];
        let slot = self.slot_of(entity, span);
        if x_low <= x_high && y_low <= y_high {
            for cx in x_low..=x_high {
                if cx < 0 || cx >= self.width {
                    continue;
                }
                for cy in y_low..=y_high {
                    if cy < 0 || cy >= self.high {
                        continue;
                    }
                    let entry = (self.width * cy + cx) as usize;
                    let size = self.bucket_sizes[entry];
                    if size == 0 {
                        self.filled[self.filled_count as usize] = entry as i32;
                        self.filled_count += 1;
                        self.occupied[cx as usize] |= 1i64 << cy;
                    }
                    let bucket = &mut self.buckets[entry];
                    if size as usize == bucket.len() {
                        bucket.resize(4.max(2 * size) as usize, 0);
                    }
                    bucket[size as usize] = slot;
                    self.bucket_sizes[entry] = size + 1;
                }
            }
        }
        self.populated = true;
    }

    fn slot_of(&mut self, entity: EntityRef, span: [i32; 4]) -> i32 {
        for (slot, &held) in self.entities.iter().enumerate() {
            if held == entity {
                self.reinserted = true;
                return slot as i32;
            }
        }
        self.entities.push(entity);
        self.spans.push(span);
        (self.entities.len() - 1) as i32
    }

    fn clear(&mut self) {
        for i in 0..self.filled_count as usize {
            let entry = self.filled[i];
            self.bucket_sizes[entry as usize] = 0;
            self.occupied[(entry % self.width) as usize] = 0;
        }
        self.filled_count = 0;
        self.entities.clear();
        self.spans.clear();
        self.reinserted = false;
        self.populated = false;
    }
}
