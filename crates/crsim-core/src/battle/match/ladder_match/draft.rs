// Native-derived.
//! A Draft battle (`BattleRecords::game_mode_drafts`). Its replay's ticks count a draft phase
//! before the battle's first step (`replay_scenario::draft`). The start cooldown runs through the
//! draft, and the first step deals every hand again from a fresh shuffle draw.

use super::super::deck_shuffle::DeckShuffle;
use super::super::match_card::MatchCard;
use super::{LadderMatch, SHUFFLE_BOUND};
use crate::battle::battle_random::BattleRandom;
use crate::battle::data::battle_records::BattleRecords;
use crate::battle::data::failure::Built;

// F10 (crafted 115841, 130338, 130615): the no-pick timeout; 721 diverges @77, 723 stops @3236.
pub const DRAFT_PHASE_TICKS: i32 = 722;

impl LadderMatch {
    pub fn replace_deck(&mut self, side: i32, deck: Vec<MatchCard>) -> Built<()> {
        self.sides[side as usize].replace_deck(deck)
    }

    /// Starts a Draft battle: what is left of the start cooldown after the draft (none: every
    /// draft, a timeout or the walked replays' picks, outlasts it).
    pub fn start_after_draft(&mut self) {
        self.start_cooldown_ticks = (self.start_cooldown_ticks - DRAFT_PHASE_TICKS).max(0);
    }

    /// The match's first deal again, at its shuffle draws, from each side's own deck (the replay's,
    /// which the draft replaced): its starting-hand flags are the ones the shuffle reads (native 150635).
    pub fn deal_before_draft(&mut self, records: &BattleRecords, own_decks: &[Vec<String>], player_words: &[i32]) -> Built<()> {
        for (side, names) in own_decks.iter().enumerate() {
            let deck = records.mode_deck(&self.game_mode, names)?;
            let order = DeckShuffle::order(&deck, self.shuffle_draws[side].wrapping_add(player_words[side]));
            self.sides[side].hand.deal(&order);
        }
        Ok(())
    }

    /// The first step's deal: the draft phase's own draws (`draws`, their bounds: a pick phase's pool and
    /// auto-picks), then each side's hand again from a new shuffle draw, the sides in `order` (the order their
    /// drafts completed), or side 0 first when it is empty.
    pub fn redeal_after_draft(&mut self, random: &mut BattleRandom, player_words: &[i32], order: &[usize], draws: &[i32]) {
        for &bound in draws {
            random.next(bound, "LadderMatch.pickPhase");
        }
        let sides: Vec<usize> = if order.is_empty() { (0..self.sides.len()).collect() } else { order.to_vec() };
        for side in sides {
            let draw = random.next(SHUFFLE_BOUND, "LadderMatch.redealAfterDraft");
            let match_side = &mut self.sides[side];
            let order = DeckShuffle::order(match_side.deck(), draw.wrapping_add(player_words[side]));
            match_side.hand.deal(&order);
        }
    }
}
