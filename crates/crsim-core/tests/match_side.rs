
mod match_support;

use crsim_core::battle::r#match::hand::Hand;
use crsim_core::battle::r#match::match_side::MatchSide;
use match_support::{eight_plain, ladder, ladder_row, no_tables};

const MAX_MANA: i32 = 10;

fn side() -> MatchSide {
    let mut side = MatchSide::new(eight_plain(), 6);
    side.hand.deal(&[0, 1, 2, 3, 4, 5, 6, 7]);
    side
}

/// One visit's regeneration at a full bar.
fn step(full_bar_ms: i32) -> i32 {
    MAX_MANA * 10000 * 50 / full_bar_ms
}

#[test]
fn the_elixir_fills_at_one_x() {
    if no_tables() {
        return;
    }
    let step = step(ladder_row().full_bar_ms[0]);
    let visits = (100000 - 60000 + step - 1) / step;
    let mut side = side();
    let mut timeline = ladder();
    for tick in 0..visits - 1 {
        timeline.advance(tick);
        side.visit(&timeline, MAX_MANA);
    }
    assert_eq!(side.elixir, 60000 + step * (visits - 1));
    timeline.advance(visits - 1);
    side.visit(&timeline, MAX_MANA);
    assert_eq!(side.elixir, 100000);
    assert_eq!(side.wasted, 60000 + step * visits - 100000);
}

#[test]
fn the_elixir_step_follows_the_rate() {
    if no_tables() {
        return;
    }
    let row = ladder_row();
    let mut side = side();
    side.play(0);
    let mut timeline = ladder();
    timeline.advance(row.rate_lengths[0] * 20);
    let before = side.elixir;
    side.visit(&timeline, MAX_MANA);
    assert_eq!(side.elixir - before, step(row.full_bar_ms[1]));
    timeline.advance((row.rate_lengths[0] + row.rate_lengths[1]) * 20);
    let before = side.elixir;
    side.visit(&timeline, MAX_MANA);
    assert_eq!(side.elixir - before, step(row.full_bar_ms[2]));
}

#[test]
fn a_play_pays_and_cycles() {
    let mut side = side();
    side.play(2);
    assert_eq!(side.elixir, 30000);
    assert_eq!(side.whole_elixir(), 3);
    assert_eq!(side.hand.slots(), [0, 1, Hand::EMPTY, 3]);
    assert_eq!(side.hand.queue(), [4, 5, 6, 7, 2]);
}

#[test]
fn the_refill_waits_one_cooldown() {
    if no_tables() {
        return;
    }
    let mut side = side();
    let mut timeline = ladder();
    timeline.advance(0);
    side.play(0);
    side.play(1);
    side.visit(&timeline, MAX_MANA);
    assert_eq!(side.hand.slots(), [4, Hand::EMPTY, 2, 3]);
    let cooldown_ms = ladder_row().cooldown_ms[0];
    assert_eq!(side.hand.cooldown_ms, cooldown_ms);
    for _ in 1..(cooldown_ms + 49) / 50 {
        side.visit(&timeline, MAX_MANA);
    }
    assert_eq!(side.hand.slots(), [4, Hand::EMPTY, 2, 3]);
    side.visit(&timeline, MAX_MANA);
    assert_eq!(side.hand.slots(), [4, 5, 2, 3]);
}

#[test]
fn an_add_clamps_at_the_cap() {
    let mut side = side();
    side.add(10000, MAX_MANA);
    assert_eq!(side.elixir, 70000);
    side.add(35000, MAX_MANA);
    assert_eq!(side.elixir, 100000);
    assert_eq!(side.wasted, 5000);
}
