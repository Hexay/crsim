//! One player's side of a match: deck, hand, elixir and evolution counts.
//! Split: match_side/play.rs holds the visit, the adds, the plays, the refusals and the spend.

mod play;

use std::sync::Arc;

use super::evolution_item::EvolutionItem;
use super::hand::Hand;
use super::match_card::MatchCard;
use crate::battle::data::failure::{Built, check_argument};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MatchSide {
    /// Shared with forks: only ever replaced whole.
    deck: Arc<[MatchCard]>,
    pub hand: Hand,
    pub elixir: i32,
    pub production_stop_ms: i32,
    pub spent: i32,
    pub wasted: i32,
    pub deploy_counter: i32,
    last_played: Option<MatchCard>,
    last_played_field: i32,
    last_played_option: i32,
    last_played_copy: Option<MatchCard>,
    last_played_copy_field: i32,
    last_played_copy_option: i32,
    slot_flags: Vec<i32>,
    evolution_counts: Vec<i32>,
    counts_unknown: Vec<bool>,
    deck_hidden: bool,
}

impl MatchSide {
    pub const SCALE: i32 = 10000;
    pub const EVOLUTION_SLOT: i32 = 1;
    pub const HERO_SLOT: i32 = 2;

    /// Every slot flag 0.
    pub fn new(deck: Vec<MatchCard>, starting_elixir: i32) -> Self {
        let flags = vec![0; deck.len()];
        Self::with_slot_flags(deck, starting_elixir, &flags).expect("one flag per card")
    }

    pub fn with_slot_flags(
        deck: Vec<MatchCard>,
        starting_elixir: i32,
        slot_flags: &[i32],
    ) -> Built<Self> {
        check_argument(slot_flags.len() == deck.len(), || {
            "a deck's slot flags are one for each card".to_owned()
        })?;
        let size = deck.len();
        Ok(MatchSide {
            deck: deck.into(),
            hand: Hand::new(),
            elixir: starting_elixir * Self::SCALE,
            production_stop_ms: 0,
            spent: 0,
            wasted: 0,
            deploy_counter: 0,
            last_played: None,
            last_played_field: 0,
            last_played_option: -1,
            last_played_copy: None,
            last_played_copy_field: 0,
            last_played_copy_option: -1,
            slot_flags: slot_flags.to_vec(),
            evolution_counts: vec![0; size],
            counts_unknown: vec![false; size],
            deck_hidden: false,
        })
    }

    pub fn slot_flags(&self, index: i32) -> i32 {
        self.slot_flags[index as usize]
    }

    pub fn evolution_count(&self, index: i32) -> i32 {
        self.evolution_counts[index as usize]
    }

    pub fn evolution_count_unknown(&self, index: i32) -> bool {
        self.counts_unknown[index as usize]
    }

    /// The item a play of a deck card carries: evolved once its count is reached, else the hero
    /// form in a hero slot, else the basic form.
    pub fn item(&self, index: i32) -> EvolutionItem {
        self.item_as(index, self.item_field(index))
    }

    /// `item(index).field` without building the item.
    pub fn item_field(&self, index: i32) -> i32 {
        if self.evolved(index) {
            EvolutionItem::EVOLVED
        } else if (self.slot_flags[index as usize] & Self::HERO_SLOT) != 0 {
            EvolutionItem::HERO
        } else {
            0
        }
    }

    /// The item of a play whose evolution field is given: the card's form of that kind, else the
    /// card itself, as libg 17.456's spell resolve (0x11673dc) plays it.
    pub fn item_as(&self, index: i32, field: i32) -> EvolutionItem {
        let card = &self.deck[index as usize];
        let spell = card.form_row(field).clone();
        let cost = spell.cost;
        EvolutionItem {
            index,
            field,
            spell,
            cost,
            count: self.evolution_counts[index as usize],
        }
    }

    fn evolved(&self, index: i32) -> bool {
        let card = &self.deck[index as usize];
        let evolved = card.form_row(MatchCard::EVO_FORM);
        // Compares by identity: form_row hands back the card itself when it has no such form.
        if std::ptr::eq(evolved, card) {
            return false;
        }
        let need = evolved.dark_elixir_cost;
        need > 0 && self.evolution_counts[index as usize] >= need
    }

    pub fn deck(&self) -> &[MatchCard] {
        &self.deck
    }

    /// Marks the deck hidden and empties the hand.
    pub fn hide_deck(&mut self) {
        self.deck_hidden = true;
        self.hand.empty();
    }

    pub fn deck_hidden(&self) -> bool {
        self.deck_hidden
    }

    pub fn replace_deck(&mut self, replaced: Vec<MatchCard>) -> Built<()> {
        check_argument(replaced.len() == self.deck.len(), || {
            "a deck is replaced by one as long".to_owned()
        })?;
        self.deck = replaced.into();
        Ok(())
    }

    pub fn last_played(&self) -> Option<&MatchCard> {
        self.last_played.as_ref()
    }

    pub fn last_played_copy(&self) -> Option<&MatchCard> {
        self.last_played_copy.as_ref()
    }

    pub fn restore_elixir(&mut self, elixir: i32) {
        self.elixir = elixir;
    }

    /// Sets the play counter and, when given, the evolution counts from a checkpoint.
    pub fn restore_counts(&mut self, plays: i32, counts: Option<&[i32]>) -> Built<()> {
        self.deploy_counter = plays;
        if let Some(counts) = counts {
            check_argument(counts.len() == self.evolution_counts.len(), || {
                "one count per deck card".to_owned()
            })?;
            self.evolution_counts.copy_from_slice(counts);
        }
        Ok(())
    }

    pub fn deck_size(&self) -> i32 {
        self.evolution_counts.len() as i32
    }

    pub fn whole_elixir(&self) -> i32 {
        self.elixir / Self::SCALE
    }

    pub fn last_played_copy_field(&self) -> i32 {
        self.last_played_copy_field
    }

    pub fn last_played_copy_option(&self) -> i32 {
        self.last_played_copy_option
    }
}
