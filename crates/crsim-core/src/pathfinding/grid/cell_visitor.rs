//! Told about each cell a scan looks at, in scan order; for tests and diagnostics.

pub trait CellVisitor {
    fn visit(&mut self, col: i32, row: i32);
}

impl<F: FnMut(i32, i32)> CellVisitor for F {
    fn visit(&mut self, col: i32, row: i32) {
        self(col, row)
    }
}
