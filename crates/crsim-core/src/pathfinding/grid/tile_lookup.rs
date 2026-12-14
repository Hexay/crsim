//! The static routing flag word of one cell, as `TileMap::bits` answers it.

pub trait TileLookup {
    fn bits(&self, col: i32, row: i32) -> i32;
}

impl<F: Fn(i32, i32) -> i32> TileLookup for F {
    fn bits(&self, col: i32, row: i32) -> i32 {
        self(col, row)
    }
}
