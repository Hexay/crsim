//! Whether one cell is water, answered as 1 or 0 by column and row.

pub trait WaterTest {
    fn water(&self, col: i32, row: i32) -> i32;
}

impl<F: Fn(i32, i32) -> i32> WaterTest for F {
    fn water(&self, col: i32, row: i32) -> i32 {
        self(col, row)
    }
}
