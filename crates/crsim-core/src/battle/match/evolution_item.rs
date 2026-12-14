//! The item a deck card's play carries: the form it is played as, its cost and the evolution count.

use super::match_card::MatchCard;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvolutionItem {
    pub index: i32,
    pub field: i32,
    pub spell: MatchCard,
    pub cost: i32,
    pub count: i32,
}

impl EvolutionItem {
    pub const EVOLVED: i32 = 1;
    pub const HERO: i32 = 2;
}
