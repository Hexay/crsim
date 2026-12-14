//! The shorter startLadderMatch overloads, the deck's champions and dealing unplayed cards again.
//! The match is `world.ladder`, the player words are `book.player_words`.

use std::collections::BTreeSet;
use std::sync::Arc;

use crate::battle::data::failure::{Built, Failure};
use crate::battle::r#match::ladder_match::LadderMatch;
use crate::battle::r#match::match_card::MatchCard;
use crate::battle::replay::npc_deck::bracket_list;
use crate::battle::r#match::match_side::MatchSide;
use crate::battle::unit::champion_controller;
use crate::battle::unit::tower_entity;
use crate::battle::unit::unit_data::UnitData;

use super::Standard1v1Battle;

impl Standard1v1Battle {
    pub fn start_ladder_match_plain(&mut self, decks: &[Vec<String>], player_words: [i32; 2]) -> Built<()> {
        let slot_flags: Vec<Vec<i32>> = decks.iter().map(|d| vec![0; d.len()]).collect();
        self.start_ladder_match_slotted(decks, player_words, &slot_flags)
    }

    pub fn start_ladder_match_slotted(
        &mut self,
        decks: &[Vec<String>],
        player_words: [i32; 2],
        slot_flags: &[Vec<i32>],
    ) -> Built<()> {
        self.start_ladder_match(decks, player_words, slot_flags, &[Vec::new(), Vec::new()])
    }

    /// One entry per deck card, None for a card that is no champion.
    pub(super) fn deck_champions(&self, side: i32, deck: &[MatchCard]) -> Built<Vec<Option<Arc<UnitData>>>> {
        let match_side = self.world.ladder.as_ref().expect("a match").side(side);
        let mut champions = Vec::new();
        let mut champion_cards = 0;
        for (index, match_card) in deck.iter().enumerate() {
            let hero = (match_side.slot_flags(index as i32) & MatchSide::HERO_SLOT) != 0;
            let form = &match_card
                .form_row(if hero { MatchCard::HERO_FORM } else { MatchCard::BASIC_FORM })
                .name;
            let champion = if match_card.mirror || match_card.variant.is_some() || match_card.is_empty_slot() {
                None
            } else {
                self.world.records().card_champion(form)?
            };
            if champion.is_some() && index < tower_entity::DECK_PASS_SLOTS {
                champion_cards += 1;
            }
            champions.push(champion);
        }
        if champion_cards > 2 {
            return Err(Failure::unsupported(format!(
                "side {side}'s deck holds {champion_cards} champion cards, more than the king's two \
                 slots, which no reference holds"
            )));
        }
        Ok(champions)
    }

    /// Whether deck place `index` of `side` may be dealt again: no queued play of its card, no evolution progress.
    pub fn redealable(&self, side: i32, index: i32) -> bool {
        let Some(ladder) = self.world.ladder.as_ref() else {
            return false;
        };
        let match_side = ladder.side(side);
        let card = &match_side.deck()[index as usize].name;
        !self.book.queued_plays.iter().any(|play| play.side == side && play.card == *card)
            && match_side.evolution_count(index) == 0
            && !match_side.evolution_count_unknown(index)
    }

    pub fn replace_unplayed_cards(&mut self, side: i32, indices: &[i32], cards: &[String]) {
        let Some(ladder) = self.world.ladder.as_ref() else {
            panic!("only a match's deck is dealt again");
        };
        let match_side = ladder.side(side);
        let mut named = BTreeSet::new();
        for &index in indices {
            if !(index >= 0 && (index as usize) < match_side.deck().len() && named.insert(index)) {
                panic!("deck indices in the deck, each once: {indices:?}");
            }
            if !self.redealable(side, index) {
                let card = &match_side.deck()[index as usize].name;
                panic!("side {side} has played {card}, which is not dealt again");
            }
        }
        let dealt = LadderMatch::deck_with(&self.world, side, indices, cards)
            .and_then(|deck| self.deck_champions(side, &deck).map(|champions| (deck, champions)));
        let (deck, champions) = match dealt {
            Ok(dealt) => dealt,
            Err(Failure::Unsupported(e)) => panic!(
                "the cards {} cannot be dealt into side {side}'s deck: {}",
                bracket_list(cards),
                e.message()
            ),
            Err(other) => panic!("{other}"),
        };
        let king = self.world.king_tower(side).expect("a king tower");
        let mut repass = false;
        let mut found = 0;
        let mut index = champions.len().min(8) as i32 - 1;
        while index >= 0 && found < 2 {
            if let Some(champion) = &champions[index as usize] {
                found += 1;
                let slot = tower_entity::champion_slot(&self.world, king, found).expect("a champion slot");
                repass |= !same(slot.champion.as_ref(), Some(champion)) || slot.deck_index != index;
            }
            index -= 1;
        }
        for n in found + 1..=2 {
            repass |= tower_entity::champion_slot(&self.world, king, n).expect("a champion slot").champion.is_some();
        }
        if repass {
            for n in 1..=2 {
                let slot = tower_entity::champion_slot(&self.world, king, n).expect("a champion slot");
                if !(slot.deploy_index == -1
                    && slot.cooldown_ms == 0
                    && (slot.state == champion_controller::UNKNOWN
                        || slot.state == champion_controller::ABSENT))
                {
                    panic!(
                        "side {side}'s champion slots have followed a play: the cards {} would change them",
                        bracket_list(cards)
                    );
                }
            }
        }
        if let Err(e) = self.world.ladder.as_mut().expect("a match").replace_deck(side, deck) {
            panic!("{e}");
        }
        if repass {
            tower_entity::champion_deck_pass(&mut self.world, king, &champions);
        }
    }
}

/// Identity of two UnitData references.
fn same(a: Option<&Arc<UnitData>>, b: Option<&Arc<UnitData>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    }
}
