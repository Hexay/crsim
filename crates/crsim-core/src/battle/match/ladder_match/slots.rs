//! LadderMatch's slot checks: which deck slots may hold an evolution or hero flag.

use super::LadderMatch;
use crate::battle::data::battle_records::BattleRecords;
use crate::battle::data::failure::{Built, Failure, check_argument};
use crate::battle::r#match::match_card::MatchCard;
use crate::battle::r#match::match_side::MatchSide;

impl LadderMatch {
    /// Refuses a deck slot flag no reference holds: a variant card in a slot, a Mirror in both,
    /// a hero slot's spell or building with no hero form, two copies of an evolution slot's card.
    pub fn check_slots(
        side: i32,
        deck: &[MatchCard],
        flags: &[i32],
        records: &BattleRecords,
    ) -> Built<()> {
        check_argument(flags.len() == deck.len(), || {
            format!("side {side}'s slot flags are not one for each card")
        })?;
        for index in 0..deck.len() {
            let flag = flags[index];
            let card = &deck[index];
            check_argument(
                (0..=(MatchSide::EVOLUTION_SLOT | MatchSide::HERO_SLOT)).contains(&flag),
                || format!("{} has slot flags {flag}", card.name),
            )?;
            if flag == 0 {
                continue;
            }
            if card.variant.is_some() {
                return Err(Failure::unsupported(format!(
                    "{} in an evolution or hero slot, which is a variant card, is held by no \
                     reference",
                    card.name
                )));
            }
            if card.mirror && flag == (MatchSide::EVOLUTION_SLOT | MatchSide::HERO_SLOT) {
                return Err(Failure::unsupported(format!(
                    "{} in a slot that is both the evolution and the hero slot, which no recorded \
                     battle holds",
                    card.name
                )));
            }
            if !records.troop_card(&card.name)? {
                if (flag & MatchSide::HERO_SLOT) != 0 && !records.spell_or_building_card(&card.name)? {
                    return Err(Failure::unsupported(format!(
                        "{} in a hero slot, which is neither a troop, a spell nor a building card, \
                         is held by no reference",
                        card.name
                    )));
                }
                if (flag & MatchSide::HERO_SLOT) != 0
                    && !card.mirror
                    && !card
                        .evolved_spells
                        .iter()
                        .any(|f| f.form == MatchCard::HERO_FORM)
                {
                    let kind = if records.spell_card(&card.name)? { "spell" } else { "building" };
                    return Err(Failure::unsupported(format!(
                        "{} in a hero slot, a {kind} card with no hero form, is held by no \
                         reference",
                        card.name
                    )));
                }
                if !records.spell_or_building_card(&card.name)? {
                    return Err(Failure::unsupported(format!(
                        "{} in an evolution slot, which is not a troop, spell or building card, is \
                         held by no reference",
                        card.name
                    )));
                }
            }
            if (flag & MatchSide::EVOLUTION_SLOT) != 0
                && deck.iter().filter(|c| c.name == card.name).count() > 1
            {
                return Err(Failure::unsupported(format!(
                    "two copies of {}, an evolution slot's card, in side {side}'s deck, which no \
                     reference holds",
                    card.name
                )));
            }
        }
        Ok(())
    }

    /// Whether a card may hold the slot flags; only the UnsupportedOperation refusals answer false.
    pub fn slot_holds(records: &BattleRecords, card: &str, flags: i32) -> Built<bool> {
        let card = records.match_card(card)?;
        match Self::check_slots(0, std::slice::from_ref(&*card), &[flags], records) {
            Ok(()) => Ok(true),
            Err(Failure::Unsupported(_)) => Ok(false),
            Err(other) => Err(other),
        }
    }
}
