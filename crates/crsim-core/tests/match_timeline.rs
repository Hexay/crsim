//! The shipped columns are read through the BattleTimeline row the Timeline is built from.

mod match_support;

use crsim_core::battle::r#match::battle_timeline::BattleTimeline;
use match_support::{ladder, ladder_row, no_tables};

#[test]
fn it_starts_at_one_x() {
    if no_tables() {
        return;
    }
    let row = ladder_row();
    let mut timeline = ladder();
    timeline.advance(0);
    assert!(timeline.first_advance);
    assert_eq!(timeline.full_bar_ms, row.full_bar_ms[0]);
    assert_eq!(timeline.next_card_cooldown_ms, row.cooldown_ms[0]);
    assert_eq!(timeline.rate, 0);
    assert_eq!(timeline.section, 0);
}

#[test]
fn the_rate_follows_the_battle_time() {
    if no_tables() {
        return;
    }
    let row = ladder_row();
    let full_bar = &row.full_bar_ms;
    let second_rate = row.rate_lengths[0] * 20;
    let third_rate = second_rate + row.rate_lengths[1] * 20;
    let mut timeline = ladder();
    timeline.advance(second_rate - 1);
    assert_eq!(timeline.full_bar_ms, full_bar[0]);
    timeline.advance(second_rate);
    assert_eq!(timeline.full_bar_ms, full_bar[1]);
    timeline.advance(third_rate - 1);
    assert_eq!(timeline.rate, 1);
    timeline.advance(third_rate);
    assert_eq!(timeline.full_bar_ms, full_bar[2]);

    let cooldowns = &row.cooldown_ms;
    let second_cooldown = row.cooldown_lengths[0] * 20;
    let third_cooldown = second_cooldown + row.cooldown_lengths[1] * 20;
    let mut timeline = ladder();
    timeline.advance(second_cooldown - 1);
    assert_eq!(timeline.next_card_cooldown_ms, cooldowns[0]);
    timeline.advance(second_cooldown);
    assert_eq!(timeline.next_card_cooldown_ms, cooldowns[1]);
    timeline.advance(third_cooldown - 1);
    assert_eq!(timeline.next_card_cooldown_ms, cooldowns[1]);
    timeline.advance(third_cooldown);
    assert_eq!(timeline.next_card_cooldown_ms, cooldowns[2]);
}

#[test]
fn equal_crowns_go_into_overtime() {
    if no_tables() {
        return;
    }
    let row = ladder_row();
    assert_eq!(row.section_types, [BattleTimeline::NORMAL, BattleTimeline::OVERTIME]);
    let overtime = row.section_lengths[0] * 20;
    let end = overtime + row.section_lengths[1] * 20;
    let mut timeline = ladder();
    timeline.advance(overtime - 1);
    timeline.advance(overtime);
    assert!(timeline.overtime());
    assert_eq!(timeline.section, 1);
    assert!(!timeline.time_up());
    timeline.advance(end - 1);
    assert!(!timeline.time_up());
    timeline.advance(end);
    assert!(timeline.time_up());
}

#[test]
fn unequal_crowns_end_at_three_minutes() {
    if no_tables() {
        return;
    }
    let overtime = ladder_row().section_lengths[0] * 20;
    let mut timeline = ladder();
    timeline.advance(overtime - 1);
    timeline.set_crowns_equal(false);
    timeline.advance(overtime);
    assert!(!timeline.overtime());
    assert_eq!(timeline.section, 0);
    assert!(timeline.time_up());
}

#[test]
fn a_frozen_timeline_stops() {
    if no_tables() {
        return;
    }
    let frozen_at = ladder_row().rate_lengths[0] * 20 - 1;
    let mut timeline = ladder();
    timeline.advance(frozen_at);
    timeline.freeze();
    timeline.advance(frozen_at + 1000);
    assert_eq!(timeline.time_ms, (frozen_at + 1000) * 50);
    assert_eq!(timeline.rate, 0);
}
