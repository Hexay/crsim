//! A game mode's battle timeline: its sections and the elixir rate and play cooldown over time.

use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "$class", rename = "BattleTimeline", rename_all = "camelCase")]
pub struct BattleTimeline {
    pub name: String,
    pub starting_elixir: i32,
    pub section_lengths: Vec<i32>,
    pub section_types: Vec<i32>,
    pub section_flags: Vec<i32>,
    pub rate_lengths: Vec<i32>,
    pub full_bar_ms: Vec<i32>,
    pub rate_visible: Vec<i32>,
    pub rate_notify: Vec<bool>,
    pub cooldown_lengths: Vec<i32>,
    pub cooldown_ms: Vec<i32>,
    pub event_times: Vec<i32>,
}

impl BattleTimeline {
    /// An ordinary section.
    pub const NORMAL: i32 = 0;

    /// Overtime: entered only while the crowns are equal, and over at the first crown.
    pub const OVERTIME: i32 = 1;

    /// Bonus time: entered only when something asks for it.
    pub const BONUS_TIME: i32 = 2;

    /// The flags of a section; a row that leaves the flags out has 0.
    pub fn section_flag(&self, section: i32) -> i32 {
        if (section as i64) < self.section_flags.len() as i64 {
            // A negative section panics in the cast, on purpose.
            self.section_flags[usize::try_from(section).expect("section index")]
        } else {
            0
        }
    }
}
