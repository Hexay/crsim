//! The item a Mirror's play carries: the card it repeats, its level fields, cost and evolution count.

use super::match_card::MatchCard;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MirrorItem {
    pub index: i32,
    pub repeats: Option<MatchCard>,
    pub mirror_level_field: i32,
    pub level_field: i32,
    pub cost: i32,
    pub field: i32,
    pub count: i32,
}

impl MirrorItem {
    pub fn level(&self) -> i32 {
        self.level_field + 1
    }
}
