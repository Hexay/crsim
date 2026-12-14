//! The routing cost of one cell by column and row: -1 rejects the cell, anything else is a weight.

pub trait CellCostLookup {
    fn cost(&self, col: i32, row: i32) -> i32;
}

impl<F: Fn(i32, i32) -> i32> CellCostLookup for F {
    fn cost(&self, col: i32, row: i32) -> i32 {
        self(col, row)
    }
}
