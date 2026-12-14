//! Per-deck facts policies read on every think: each deck card's info and the elixir value of each unit.
//! Built once per pair of decks and shared (Arc) by every rollout policy of a planner decision; rebuilding
//! them per think was about half of the planner's CPU (perf, 2026-11-29).

use std::collections::HashMap;
use std::sync::Arc;

use crate::game::Game;
use crate::perception;
use crate::roles::{self, CardInfo};

pub struct DeckInfo {
    names: [Vec<String>; 2],
    /// Per side and deck index, slot -1.
    cards: [Vec<Option<CardInfo>>; 2],
    /// perception::unit_values of these decks.
    pub values: HashMap<String, i64>,
}

impl DeckInfo {
    pub fn of(game: &Game) -> Self {
        let names = [0, 1].map(|s| game.side(s).deck().iter().map(|c| c.name.clone()).collect::<Vec<_>>());
        let cards = [0, 1].map(|s| (0..names[s as usize].len() as i32).map(|i| roles::deck_card(game, s, i, -1)).collect());
        DeckInfo { names, cards, values: perception::unit_values(game) }
    }

    /// Whether `game`'s decks are still the ones this was built from (a determinization or reveal changes them).
    pub fn matches(&self, game: &Game) -> bool {
        (0..2).all(|s| game.side(s).deck().iter().map(|c| &c.name).eq(self.names[s as usize].iter()))
    }

    /// The info of `side`'s deck card `deck_index`, played from hand slot `slot` (-1 when unknown).
    pub fn card(&self, side: i32, deck_index: i32, slot: i32) -> Option<CardInfo> {
        let mut c = self.cards[side as usize].get(usize::try_from(deck_index).ok()?)?.clone()?;
        c.slot = slot;
        Some(c)
    }

    /// roles::hand from the cache.
    pub fn hand(&self, game: &Game, side: i32) -> Vec<CardInfo> {
        (0..4).filter(|&slot| game.playable(side, slot).is_some()).filter_map(|slot| self.card(side, game.hand(side)[slot as usize], slot)).collect()
    }
}

/// The info in `cached` while it matches `game`, else a fresh one, stored there.
pub fn current(cached: &mut Option<Arc<DeckInfo>>, game: &Game) -> Arc<DeckInfo> {
    match cached {
        Some(d) if d.matches(game) => d.clone(),
        _ => cached.insert(Arc::new(DeckInfo::of(game))).clone(),
    }
}
