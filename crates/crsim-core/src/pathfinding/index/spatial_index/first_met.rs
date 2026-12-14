//! The point queries' bucket walk answered from the slots' spans. The walk goes column by
//! column, rows ascending, a bucket in slot order, and meets an entity first in the lowest (column, row) where
//! its span and the query's box meet; sorting by that key and the slot gives the walk's order.

use super::SpatialIndex;

/// Slots the keys hold; a bigger index walks the buckets.
const SLOTS: usize = 64;

impl SpatialIndex {
    /// Each slot `accepted` passes, once, in the order the walk over the box first meets it; false (nothing
    /// visited) when the spans can't tell that order. `accepted` must only read: the walk asks it in another order.
    pub(super) fn visit_first_met(
        &self,
        [x_low, x_high, y_low, y_high]: [i32; 4],
        accepted: impl Fn(i32) -> bool,
        mut visit: impl FnMut(i32),
    ) -> bool {
        let cells = &*self.cells;
        if cells.reinserted || cells.spans.len() > SLOTS || cells.width > 1 << 10 {
            return false;
        }
        let (cx_low, cx_high) = (x_low.max(0), x_high.min(cells.width - 1));
        let (cy_low, cy_high) = (y_low.max(0), y_high.min(cells.high - 1));
        let mut keys = [0u32; SLOTS];
        let mut found = 0;
        for (slot, span) in cells.spans.iter().enumerate() {
            let (cx, cy) = (span[0].max(cx_low), span[2].max(cy_low));
            if cx > span[1].min(cx_high) || cy > span[3].min(cy_high) || !accepted(slot as i32) {
                continue;
            }
            keys[found] = ((cx as u32) << 22) | ((cy as u32) << 16) | slot as u32;
            found += 1;
        }
        let keys = &mut keys[..found];
        keys.sort();
        for &key in keys.iter() {
            visit((key & 0xffff) as i32);
        }
        true
    }
}
