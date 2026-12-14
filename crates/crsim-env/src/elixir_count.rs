//! A side's elixir as the other side's player counts it from what the screen shows, in elixir scale.
//! The shown gains are counted by crsim-core's `WorldEvents::take_shown_gain`.

use crsim_core::battle::r#match::match_side::MatchSide;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ElixirCount {
    elixir: i32,
    stop_ms: i32,
}

impl ElixirCount {
    pub fn start(&mut self, elixir: i32) {
        self.elixir = elixir;
        self.stop_ms = 0;
    }

    pub fn elixir(&self) -> i32 {
        self.elixir
    }

    pub fn regenerate(&mut self, full_bar_ms: i32, max_elixir: i32) {
        if full_bar_ms == 0 {
            return;
        }
        if self.stop_ms >= 1 {
            self.stop_ms = self.stop_ms.max(50) - 50;
            return;
        }
        let step = max_elixir * 500_000 / full_bar_ms;
        if step >= 1 {
            self.elixir = (self.elixir + step).min(max_elixir * MatchSide::SCALE);
        }
    }

    pub fn play(&mut self, cost: i32, production_stop_ms: i32) {
        self.spend(if cost > 0 { cost * MatchSide::SCALE } else { 0 });
        if production_stop_ms >= 1 {
            self.stop_ms = production_stop_ms;
        }
    }

    pub fn gain(&mut self, amount: i32, max_elixir: i32) {
        if amount >= 1 {
            self.elixir = (self.elixir + amount).min(max_elixir * MatchSide::SCALE);
        }
    }

    pub fn spend(&mut self, amount: i32) {
        self.elixir -= amount.min(self.elixir);
    }
}
