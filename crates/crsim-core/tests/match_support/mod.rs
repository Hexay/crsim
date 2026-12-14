//! Shared setup for the battle/match tests: the shipped Ladder timeline and plain cards.
#![allow(dead_code)]

#[path = "../common/mod.rs"]
mod common;

use std::sync::{Arc, OnceLock};

use crsim_core::battle::data::battle_records::BattleRecords;
use crsim_core::battle::r#match::battle_timeline::BattleTimeline;
use crsim_core::battle::r#match::match_card::MatchCard;
use crsim_core::battle::r#match::timeline::Timeline;
use crsim_tables::battle::data::game_tables::GameTables;
#[allow(unused_imports)]
pub use common::no_tables;

/// The tables' Ladder game-mode timeline.
pub fn ladder_row() -> &'static BattleTimeline {
    static ROW: OnceLock<BattleTimeline> = OnceLock::new();
    ROW.get_or_init(|| {
        let tables = Arc::new(GameTables::load(&common::tables_dir()).expect("tables load"));
        BattleRecords::new(tables)
            .game_mode_timeline("Ladder")
            .expect("Ladder timeline")
    })
}

pub fn ladder() -> Timeline {
    Timeline::new(ladder_row().clone())
}

/// A basic card: no elixir production stop, no spell variant.
pub fn card(name: &str, cost: i32, force: bool, omit: bool, mirror: bool) -> MatchCard {
    MatchCard::basic(name.to_owned(), cost, force, omit, 0, mirror, None)
}

pub fn eight_plain() -> Vec<MatchCard> {
    (0..8).map(|i| card(&format!("Card{i}"), 3, false, false, false)).collect()
}
