//! Per-cell search state, one struct per cell, valid only under the current search's generation.
//! A new search bumps the generation instead of clearing: a cell whose `priced` or `visit`
//! generation is older reads as unpriced or unvisited, as freshly cleared arrays would. Every other
//! field is written before the search reads it (see `Run::new` for the start and goal).

pub(super) const UNVISITED: u32 = 0;
pub(super) const OPEN: u32 = 1;
pub(super) const CLOSED: u32 = 2;

/// Generations stay below this so `generation << 2 | state` fits a u32.
const GENERATIONS: u32 = 1 << 30;

/// Aligned to 32 so a cell is one shift from its index.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(align(32))]
pub(in crate::pathfinding::grid) struct CellWork {
    /// The generation that priced `cost`.
    pub(super) priced: u32,
    /// `generation << 2 | state`.
    pub(super) visit: u32,
    pub(super) cost: i32,
    pub(super) carried: i32,
    pub(super) priority: i32,
    pub(super) parent: i32,
    /// The node's index in the open set while it is open.
    pub(super) slot: i32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::pathfinding::grid) struct Work {
    pub(super) cells: Vec<CellWork>,
    pub(super) generation: u32,
}

impl Work {
    /// Starts a search over `cells` cells: every cell unpriced and unvisited.
    pub(super) fn begin(&mut self, cells: usize) {
        if self.cells.len() != cells {
            self.cells = vec![CellWork::default(); cells];
            self.generation = 0;
        }
        self.generation += 1;
        if self.generation >= GENERATIONS {
            self.cells.fill(CellWork::default());
            self.generation = 1;
        }
    }

    pub(super) fn state(&self, cell: usize) -> u32 {
        let visit = self.cells[cell].visit;
        if visit >> 2 == self.generation {
            visit & 3
        } else {
            UNVISITED
        }
    }

    pub(super) fn set_state(&mut self, cell: usize, state: u32) {
        self.cells[cell].visit = self.generation << 2 | state;
    }
}
