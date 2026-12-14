//! The index's queries: buckets x outer, y inner (occupied rows ascending), each bucket in
//! insertion order. Pooled queries answer `None` when no result list is free.

use super::{BUCKET_SHIFT, SpatialIndex};
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::index::shape_tests;
use crate::pathfinding::index::spatial_query::SpatialQuery;
use crate::pathfinding::math::fixed_math;

impl SpatialIndex {
    /// The slots of the occupied buckets over columns `x_low..=x_high` and `row_range`, in visiting
    /// order, handed to `visit` one by one.
    fn visit_slots(&self, x_low: i32, x_high: i32, row_range: i64, mut visit: impl FnMut(i32)) {
        let last_cx = x_high.min(self.cells.width - 1);
        let mut cx = x_low.max(0);
        while cx <= last_cx {
            let mut rows = self.cells.occupied[cx as usize] & row_range;
            while rows != 0 {
                let entry = (self.cells.width * rows.trailing_zeros() as i32 + cx) as usize;
                let slots = &self.cells.buckets[entry];
                for &slot in &slots[..self.cells.bucket_sizes[entry] as usize] {
                    visit(slot);
                }
                rows &= rows.wrapping_sub(1);
            }
            cx += 1;
        }
    }

    /// Crown towers move to the end when the query asks for it.
    pub fn query(&self, w: &impl GridEntities, query: SpatialQuery) -> Option<Vec<EntityRef>> {
        let mut result = Vec::new();
        self.query_into(w, query, &mut result).then_some(result)
    }

    /// `query` into `result` (cleared first, its storage reused); false when no list is free.
    pub fn query_into(
        &self,
        w: &impl GridEntities,
        query: SpatialQuery,
        result: &mut Vec<EntityRef>,
    ) -> bool {
        result.clear();
        if !self.take_result_list() {
            return false;
        }
        let x_low = (query.x - query.radius) >> BUCKET_SHIFT;
        let x_high = (query.x + query.radius) >> BUCKET_SHIFT;
        let y_low = (query.y - query.radius) >> BUCKET_SHIFT;
        let y_high = (query.y + query.radius) >> BUCKET_SHIFT;
        if x_low > x_high || y_low > y_high {
            return true;
        }
        let accepted = |slot: i32| {
            let entity = self.cells.entities[slot as usize];
            !(query.type_mask >= 1
                && (((query.type_mask as u32).wrapping_shr(w.grid(entity).entity_type as u32)) & 1) == 0)
                && !(query.exclude_team != -1 && Self::team(w, entity) == query.exclude_team)
                && Self::accepts(w, entity, &query)
        };
        let entities = &self.cells.entities;
        let bounds = [x_low, x_high, y_low, y_high];
        if !self.visit_first_met(bounds, accepted, |slot| result.push(entities[slot as usize])) {
            let row_range = self.row_range(y_low, y_high);
            let mut seen = self.take_marks();
            self.visit_slots(x_low, x_high, row_range, |slot| {
                // The reference marks only an accepted entity, but its retest answers as the first (the
                // tests read nothing a query changes), so every entity met is marked and tested once.
                if Self::marked(&seen, slot) {
                    return;
                }
                Self::mark(&mut seen, slot);
                if accepted(slot) {
                    result.push(entities[slot as usize]);
                }
            });
        }
        if !result.is_empty() && query.kings_last {
            Self::move_kings_last(w, result);
        }
        true
    }

    /// The buckets over the segment's box widened by `width`; unlike the point queries, a rejected
    /// entity is marked too and never tested again.
    #[allow(clippy::too_many_arguments)]
    pub fn segment_query(
        &self,
        ax: i32,
        ay: i32,
        bx: i32,
        by: i32,
        width: i32,
        mut accepts: impl FnMut(EntityRef) -> bool,
    ) -> Option<Vec<EntityRef>> {
        if !self.take_result_list() {
            return None;
        }
        let mut result = Vec::new();
        let x_low = (ax.min(bx) - width) >> BUCKET_SHIFT;
        let x_high = (ax.max(bx) + width) >> BUCKET_SHIFT;
        let y_low = (ay.min(by) - width) >> BUCKET_SHIFT;
        let y_high = (ay.max(by) + width) >> BUCKET_SHIFT;
        if x_low > x_high || y_low > y_high {
            return Some(result);
        }
        let row_range = self.row_range(y_low, y_high);
        let mut seen = self.take_marks();
        self.visit_slots(x_low, x_high, row_range, |slot| {
            if Self::marked(&seen, slot) {
                return;
            }
            Self::mark(&mut seen, slot);
            let entity = self.cells.entities[slot as usize];
            if accepts(entity) {
                result.push(entity);
            }
        });
        Some(result)
    }

    /// Centre strictly within the radius (saturating squared distance), no collision radius, after
    /// the filter. Only an accepted entity is marked: a rejected one is retested in its next bucket.
    pub fn centre_query(
        &self,
        w: &impl GridEntities,
        x: i32,
        y: i32,
        radius: i32,
        mut passes: impl FnMut(EntityRef) -> bool,
    ) -> Option<Vec<EntityRef>> {
        if !self.take_result_list() {
            return None;
        }
        let mut result = Vec::new();
        let x_low = (x - radius) >> BUCKET_SHIFT;
        let x_high = (x + radius) >> BUCKET_SHIFT;
        if x_low > x_high {
            return Some(result);
        }
        let y_low = (y - radius) >> BUCKET_SHIFT;
        let y_high = (y + radius) >> BUCKET_SHIFT;
        if y_low > y_high {
            return Some(result);
        }
        let reach = radius * radius;
        let row_range = self.row_range(y_low, y_high);
        let mut seen = self.take_marks();
        self.visit_slots(x_low, x_high, row_range, |slot| {
            if Self::marked(&seen, slot) {
                return;
            }
            let entity = self.cells.entities[slot as usize];
            if !passes(entity) {
                return;
            }
            let e = w.grid(entity);
            if fixed_math::squared_distance(e.x, e.y, x, y) < reach {
                Self::mark(&mut seen, slot);
                result.push(entity);
            }
        });
        Some(result)
    }

    /// A building by its square overlapping the box, anything else by its circle meeting it, after
    /// the filter; only an accepted entity is marked. Not drawn from the pool.
    pub fn box_query(
        &self,
        w: &impl GridEntities,
        x: i32,
        y: i32,
        half_width: i32,
        half_height: i32,
        mut passes: impl FnMut(EntityRef) -> bool,
    ) -> Vec<EntityRef> {
        let mut result = Vec::new();
        let x_low = (x - half_width) >> BUCKET_SHIFT;
        let x_high = (x + half_width) >> BUCKET_SHIFT;
        if x_low > x_high {
            return result;
        }
        let y_low = (y - half_height) >> BUCKET_SHIFT;
        let y_high = (y + half_height) >> BUCKET_SHIFT;
        if y_low > y_high {
            return result;
        }
        let row_range = self.row_range(y_low, y_high);
        let mut seen = self.take_marks();
        self.visit_slots(x_low, x_high, row_range, |slot| {
            if Self::marked(&seen, slot) {
                return;
            }
            let entity = self.cells.entities[slot as usize];
            if !passes(entity) {
                return;
            }
            let inside = if w.grid(entity).building {
                shape_tests::box_overlap(w, entity, x, y, half_width, half_height)
            } else {
                shape_tests::within_box(
                    w,
                    entity,
                    x - half_width,
                    y - half_height,
                    2 * half_width,
                    2 * half_height,
                )
            };
            if inside {
                Self::mark(&mut seen, slot);
                result.push(entity);
            }
        });
        result
    }

    /// Every indexed entity once over every bucket; with `kings_last` the non-crown-towers first,
    /// then the crown towers, each group in bucket order.
    pub fn list_query(&self, w: &impl GridEntities, kings_last: bool) -> Option<Vec<EntityRef>> {
        if !self.take_result_list() {
            return None;
        }
        let mut result = Vec::new();
        let mut seen = self.take_marks();
        for cx in 0..self.cells.width {
            for cy in 0..self.cells.high {
                let entry = (self.cells.width * cy + cx) as usize;
                let slots = &self.cells.buckets[entry];
                for &slot in &slots[..self.cells.bucket_sizes[entry] as usize] {
                    if !Self::marked(&seen, slot) {
                        Self::mark(&mut seen, slot);
                        result.push(self.cells.entities[slot as usize]);
                    }
                }
            }
        }
        if kings_last {
            let mut partitioned = Vec::with_capacity(result.len());
            for &entity in &result {
                if !w.grid(entity).crown_tower {
                    partitioned.push(entity);
                }
            }
            for &entity in &result {
                if w.grid(entity).crown_tower {
                    partitioned.push(entity);
                }
            }
            return Some(partitioned);
        }
        Some(result)
    }
}
