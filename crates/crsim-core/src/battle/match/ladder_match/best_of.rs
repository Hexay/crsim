// Native-derived.
//! A best-of (BestOfGame) round's match: the round ends where Ladder's match would (`decided`, no tiebreaker
//! left) but without `end`; the match runner (replay/best_of_run.rs) clears the field, records the round and
//! calls `end` only when the match is won (libg FUN_011d1f90).

use super::super::deck_shuffle::DeckShuffle;
use super::super::match_side::MatchSide;
use super::{LadderMatch, LadderWorld, SHUFFLE_BOUND};
use crate::battle::battle_random::BattleRandom;
use crate::battle::data::battle_records::BattleRecords;
use crate::battle::data::failure::Built;

/// A best-of match ends once its end timer passes 999 ms (libg FUN_00e10c70), not the end screen delay.
const BEST_OF_END_MS: i32 = 1000;
/// The wait on a drain tied at 1 hit point (libg driver +0x1f8).
const SETTLE_MS: i32 = 2500;

impl LadderMatch {
    pub fn play_best_of(&mut self) {
        self.best_of = true;
    }

    /// A later round's match carries the fallen kings' circle on: libg's rebuild keeps it, so a king falling
    /// after an earlier round's circle has grown circles the whole arena at once (CW 193207's second round).
    pub fn carry_round(&mut self, previous: &LadderMatch) {
        self.circle_ms = previous.circle_ms;
    }

    pub(super) fn end_delay(&self) -> i32 {
        if self.best_of { BEST_OF_END_MS } else { self.end_delay_ms }
    }

    /// The round is over (libg FUN_00e115dc): Ladder would end the match here.
    pub fn round_over(w: &mut impl LadderWorld) -> bool {
        Self::decided(w) && !Self::tiebreaker_armed(w)
    }

    /// libg FUN_011d1b28 at a round's end: the tiebreaker's clearing, the count of what it cleared. Hits are
    /// held from here on, as in the tiebreaker: what the clearing leaves deals no damage (natives 043901, 044849).
    pub fn clear_round(w: &mut impl LadderWorld) -> i32 {
        w.set_hits_held(true);
        Self::clear_field(w)
    }

    /// The tiebreaker's drain step. A best-of drain tied at 1 hit point drains nothing for SETTLE_MS (libg
    /// FUN_011d1784), then drains only the side a battle-random draw of 2 names (FUN_011d1c88(…, 0, 1)):
    /// crafted natives 20261204-184039 (draw 1, side 1) and 20261204-184937 (draw 0, side 0).
    pub(super) fn drain_or_settle(w: &mut impl LadderWorld) {
        if !(w.ladder().best_of && Self::lowest_tied(w) && Self::lowest_tower(w) == 1) {
            Self::drain(w);
            return;
        }
        w.ladder_mut().tied_at_one_ms += 50;
        if w.ladder().tied_at_one_ms > SETTLE_MS {
            let side = w.draw(2, "LadderMatch.settleTie");
            Self::drain_side(w, side, Self::drain_step(1));
        }
    }

    /// A round's battle starts after `steps` deck pick steps, which count toward its start cooldown as a
    /// draft's do (native 052432: a play at the second round's tick 30 runs).
    pub fn start_after_picks(&mut self, steps: i32) {
        self.start_cooldown_ticks = (self.start_cooldown_ticks - steps).max(0);
    }

    /// The round's winner by crowns, -1 for a tie.
    pub fn round_winner(w: &mut impl LadderWorld) -> i32 {
        let (taken0, taken1) = (Self::crowns(w, 0), Self::crowns(w, 1));
        if taken0 == taken1 { -1 } else if taken0 > taken1 { 0 } else { 1 }
    }

    /// The match's end (libg FUN_00e19a7c), won by `winner` (the side with two rounds).
    pub fn end_best_of(w: &mut impl LadderWorld, winner: i32) {
        Self::end(w);
        w.ladder_mut().winner = winner;
    }

    /// libg FUN_00e1d200 between rounds: each side's elixir back to the timeline's start.
    pub fn restart_elixir(&mut self) {
        let starting = self.timeline.row().starting_elixir * MatchSide::SCALE;
        for side in &mut self.sides {
            side.restore_elixir(starting);
        }
    }

    /// A deck pick (libg FUN_00e24f78): the side plays `names` from now, dealt from a new shuffle draw.
    pub fn pick_deck(
        &mut self,
        random: &mut BattleRandom,
        records: &BattleRecords,
        side: i32,
        names: &[String],
        slot_flags: &[i32],
        word: i32,
    ) -> Built<()> {
        let deck = records.mode_deck(&self.game_mode, names)?;
        let mut picked = MatchSide::with_slot_flags(deck, self.timeline.row().starting_elixir, slot_flags)?;
        let draw = random.next(SHUFFLE_BOUND, "LadderMatch.pickDeck");
        let order = DeckShuffle::order(picked.deck(), draw.wrapping_add(word));
        picked.hand.deal(&order);
        self.sides[side as usize] = picked;
        Ok(())
    }
}
