//! The search's open set: `RouteSearchHeap`'s exact order (strict-lower sift-up, right-child-first
//! sift-down) over `(priority, node)` entries, with each node's slot kept in its cell so a refresh
//! finds it without `index_of`'s scan. Sifts move a hole instead of swapping, which places every
//! entry where the swaps would.

use super::work::CellWork;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::pathfinding::grid) struct OpenSet {
    entries: Vec<(i32, i32)>,
    size: usize,
}

impl OpenSet {
    pub(super) fn clear(&mut self) {
        self.size = 0;
    }

    pub(super) fn size(&self) -> i32 {
        self.size as i32
    }

    pub(super) fn is_empty(&self) -> bool {
        self.size == 0
    }

    pub(super) fn add(&mut self, cells: &mut [CellWork], node: i32, priority: i32) {
        if self.size == self.entries.len() {
            self.entries.push((priority, node));
        } else {
            self.entries[self.size] = (priority, node);
        }
        self.size += 1;
        self.sift_up(cells, self.size - 1, (priority, node));
    }

    /// The node's priority fell to `priority`: `RouteSearchHeap`'s `sift_up(index_of(node))`.
    pub(super) fn lower(&mut self, cells: &mut [CellWork], node: i32, priority: i32) {
        let slot = cells[node as usize].slot as usize;
        self.sift_up(cells, slot, (priority, node));
    }

    pub(super) fn pop(&mut self, cells: &mut [CellWork]) -> i32 {
        let top = self.entries[0].1;
        self.size -= 1;
        if self.size > 0 {
            let last = self.entries[self.size];
            self.sift_down(cells, last);
        }
        top
    }

    fn sift_up(&mut self, cells: &mut [CellWork], mut i: usize, item: (i32, i32)) {
        while i > 0 {
            let parent = (i - 1) / 2;
            let above = self.entries[parent];
            if item.0 >= above.0 {
                break;
            }
            self.entries[i] = above;
            cells[above.1 as usize].slot = i as i32;
            i = parent;
        }
        self.entries[i] = item;
        cells[item.1 as usize].slot = i as i32;
    }

    fn sift_down(&mut self, cells: &mut [CellWork], item: (i32, i32)) {
        let size = self.size;
        let mut i = 0usize;
        loop {
            let mut best = i;
            let mut best_priority = item.0;
            let right = 2 * i + 2;
            let left = 2 * i + 1;
            if right < size && best_priority > self.entries[right].0 {
                best = right;
                best_priority = self.entries[right].0;
            }
            if left < size && best_priority > self.entries[left].0 {
                best = left;
            }
            if best == i {
                break;
            }
            let below = self.entries[best];
            self.entries[i] = below;
            cells[below.1 as usize].slot = i as i32;
            i = best;
        }
        self.entries[i] = item;
        cells[item.1 as usize].slot = i as i32;
    }
}
