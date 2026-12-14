//! What a side may know of its opponent's cards live: only what the opponent has played (the live
//! client never receives the deck). Elixir stays exact.

use crate::decks;
use crate::game::Game;
use crate::rng::Rng;

/// How much a policy knows of the opponent's cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Info {
    /// The opponent's whole deck and hand (sim only).
    Perfect,
    /// Played cards only, as live.
    #[default]
    Revealed,
}

impl Info {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s {
            "perfect" => Ok(Info::Perfect),
            "revealed" => Ok(Info::Revealed),
            other => Err(format!("unknown info mode {other}")),
        }
    }
}

/// `side`'s distinct played deck indices, first play first.
pub fn revealed(game: &Game, side: i32) -> Vec<i32> {
    let mut out: Vec<i32> = Vec::new();
    for &i in game.played(side) {
        if !out.contains(&i) {
            out.push(i);
        }
    }
    out
}

/// `side`'s hand as its opponent can know it: (deck indices known to be in hand, unknown slots).
/// The hand cycles FIFO, so the last four plays sit in the queue and every other revealed card is in hand.
pub fn known_hand(game: &Game, side: i32) -> (Vec<i32>, usize) {
    let played = game.played(side);
    let queued = &played[played.len().saturating_sub(4)..];
    let known: Vec<i32> = revealed(game, side).into_iter().filter(|i| !queued.contains(i)).collect();
    let unknown = 4usize.saturating_sub(known.len());
    (known, unknown)
}

/// Replaces `side`'s unrevealed deck cards with a sample from the pool's cards not already in its deck.
pub fn determinize(game: &mut Game, side: i32, rng: &mut Rng) {
    let shown = revealed(game, side);
    let size = game.side(side).deck().len() as i32;
    // A queued play's card is not revealed yet but can't be dealt again (Standard1v1Battle::redealable).
    let hidden: Vec<i32> = (0..size).filter(|&i| !shown.contains(&i) && game.redealable(side, i)).collect();
    if hidden.is_empty() {
        return;
    }
    let names: Vec<String> = (0..size).filter(|i| !hidden.contains(i)).map(|i| game.card(side, i).name.clone()).collect();
    let mut prior: Vec<&str> = Vec::new();
    for (_, deck) in decks::POOL.iter() {
        for card in deck {
            if !prior.contains(card) && !names.iter().any(|n| n == card) {
                prior.push(card);
            }
        }
    }
    let mut cards = Vec::new();
    for _ in &hidden {
        let pick = rng.below(prior.len() as u32) as usize;
        cards.push(prior.swap_remove(pick).to_owned());
    }
    game.replace_unplayed(side, &hidden, &cards);
}
