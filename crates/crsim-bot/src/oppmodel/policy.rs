//! A player driven by the count tables: each think tick plays with the situation's learned chance, picks an
//! affordable card by its choice rate and puts a troop at the medoid of its learned placements (spells: see
//! `spell_target`).

use std::sync::Arc;

use super::record::THINK_TICKS;
use crate::deckinfo::{self, DeckInfo};
use super::situation::Situation;
use super::tables::CountTables;
use crate::game::{Deploy, Game};
use crate::perception::{self, Unit};
use crate::policy::Policy;
use crate::rng::Rng;
use crate::roles::{self, CardInfo, Kind};

const AFTER_PLAY_TICKS: i32 = 10;
const PLACE_DRAWS: usize = 12;

pub struct TablePolicy {
    model: Arc<CountTables>,
    rng: Rng,
    deck: Option<Arc<DeckInfo>>,
    next_tick: i32,
    intent: bool,
}

impl TablePolicy {
    pub fn new(model: Arc<CountTables>, seed: u64) -> Self {
        TablePolicy { model, rng: Rng::new(seed), deck: None, next_tick: 0, intent: false }
    }

    /// Starts from a shared deck cache (deckinfo), rebuilt only if the decks differ.
    pub fn with_deck(mut self, deck: Arc<DeckInfo>) -> Self {
        self.deck = Some(deck);
        self
    }

    /// The draw closest to all the others, side-local and canonical.
    fn medoid(&self, card: &str, situation: &Situation) -> Option<(i32, i32)> {
        let draws: Vec<(i32, i32)> = (0..PLACE_DRAWS)
            .filter_map(|i| {
                let r = (i as f64 + 0.5) / PLACE_DRAWS as f64;
                self.model.place(card, situation.key, situation.threat, r)
            })
            .collect();
        let spread = |a: &(i32, i32)| draws.iter().map(|b| (a.0 - b.0).abs() as i64 + (a.1 - b.1).abs() as i64).sum::<i64>();
        draws.iter().min_by_key(|a| spread(a)).copied()
    }
}

impl Policy for TablePolicy {
    fn act(&mut self, game: &Game, side: i32) -> Option<Deploy> {
        let tick = game.tick();
        if tick < self.next_tick {
            return None;
        }
        self.next_tick = tick + THINK_TICKS;
        let deck = deckinfo::current(&mut self.deck, game);
        let situation = Situation::of(game, side, &deck.values);
        // A decided play waits for elixir instead of being dropped: players hold the intent until they can pay.
        if !self.intent && self.rng.unit() >= self.model.play_prob(situation.key) {
            return None;
        }
        self.intent = true;
        let elixir = game.free_elixir(side);
        let cards: Vec<(CardInfo, f64)> = deck
            .hand(game, side)
            .into_iter()
            .filter(|c| c.cost <= elixir)
            .map(|c| {
                let score = self.model.card_score(&c.name, situation.key, situation.threat_unit.as_deref());
                (c, score)
            })
            .collect();
        let total: f64 = cards.iter().map(|c| c.1).sum();
        let mut r = self.rng.unit() * total;
        let (card, _) = cards.iter().find(|c| {
            r -= c.1;
            r < 0.0
        }).or(cards.last())?;
        let deploy = match card.kind {
            Kind::Spell { .. } => spell_target(game, side, card)?,
            Kind::Troop { .. } => {
                let (x, y) = self.medoid(&card.name, &situation)?;
                Deploy { slot: card.slot, x: situation.canon_x(x), y: game.mirror_y(side, y) }
            }
        };
        self.next_tick = tick + AFTER_PLAY_TICKS;
        self.intent = false;
        Some(deploy)
    }
}

/// Spells go where they hit the most enemy value: learned spell placements are multi-modal (each lane, each
/// tower), so their medoid lands between targets.
fn spell_target(game: &Game, side: i32, card: &CardInfo) -> Option<Deploy> {
    let enemies: Vec<Unit> = perception::units(game).into_iter().filter(|u| u.side != side).collect();
    let refs: Vec<&Unit> = enemies.iter().collect();
    let towers = game.towers();
    let spots = enemies.iter().map(|u| (u.x, u.y)).chain(towers.iter().filter(|t| t.side != side && t.hp > 0).map(|t| (t.x, t.y)));
    let (x, y) = spots.max_by_key(|&(x, y)| roles::spell_value(card, &refs, x, y))?;
    Some(Deploy { slot: card.slot, x, y })
}
