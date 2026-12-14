//! A yes/no question about one cell, answered as 1 or 0 by column and row.

pub trait CellPredicate {
    fn test(&self, col: i32, row: i32) -> i32;
}

impl<F: Fn(i32, i32) -> i32> CellPredicate for F {
    fn test(&self, col: i32, row: i32) -> i32 {
        self(col, row)
    }
}
