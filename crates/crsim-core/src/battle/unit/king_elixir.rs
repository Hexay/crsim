//! The elixir a battle's world reads and moves per side, which the match supplies.

/// Elixir units per whole elixir.
pub const SCALE: i32 = 10000;

pub trait KingElixir {
    fn whole_elixir(&self, side: i32) -> i32;
    fn elixir(&self, side: i32) -> i32;
    fn spend(&mut self, side: i32, amount: i32);
    fn add(&mut self, side: i32, amount: i32);
    fn max_mana(&self) -> i32;
}
