//! The Ladder match as the battle's mode: decks, hands, elixir, timeline, end and tiebreaker.
//! The world holds the match; mode calls are associated fns over the world (`LadderWorld`). Split: end.rs (end,
//! tiebreaker, crowns, kings), items.rs, given_mirror.rs, slots.rs, world.rs, team.rs (2v2), best_of.rs (a best-of round).

mod best_of;
pub mod draft;
mod end;
mod given_mirror;
mod items;
mod slots;
mod team;
mod touchdown;
mod world;

pub use team::{TEAM_PLAYERS, TEAM_VS_TEAM};
pub use touchdown::{KIND_REFEREE, Referee, TOUCHDOWN_FROZEN, Touchdown, goal_row};
pub use world::{ClearedKind, LadderHost, LadderWorld};

use crate::battle::battle::Battle;
use crate::battle::battle_random::BattleRandom;
use crate::battle::data::battle_records::BattleRecords;
use crate::battle::data::failure::{Built, check_argument};
use crate::pathfinding::grid_entities::EntityRef;

use super::deck_shuffle::DeckShuffle;
use super::match_side::MatchSide;
use super::timeline::Timeline;

pub const GAME_MODE: &str = "Ladder";
const SHUFFLE_BOUND: i32 = 0x0fffffff;
pub const OVER: i32 = 4;
pub const KING_DEAD: i32 = 8;
pub const NOT_IN_HAND: i32 = 9;
pub const START_COOLDOWN: i32 = 0x16;
pub const NOT_ENOUGH_ELIXIR: i32 = 0xd;
const MIRROR_LEVEL_OFFSET: &str = "MIRROR_LEVEL_OFFSET";
const MIRROR_EVO_LEVEL_OFFSET: &str = "MIRROR_EVO_LEVEL_OFFSET";
const LEVEL_FIELD_BITS: i32 = 7;
const NEUTRAL_SIDE: i32 = 100;
const CLEARING_UNTIL_MS: i32 = 1450;
const DRAIN_FROM_MS: i32 = 3250;

#[derive(Clone, Debug)]
pub struct LadderMatch {
    /// The game mode row the match is played under.
    pub game_mode: String,
    pub timeline: Timeline,
    max_mana: i32,
    mirror_level_offset: i32,
    excluded_evolutions: Vec<Vec<String>>,
    pub start_cooldown_ticks: i32,
    sides: Vec<MatchSide>,
    shuffle_draws: Vec<i32>,
    end_delay_ms: i32,
    /// A best-of round (best_of.rs): the round's end is the match runner's, not `end`.
    best_of: bool,
    arena_length: i32,
    ended: bool,
    end_timer_ms: i32,
    winner: i32,
    circle_ms: i32,
    last_ticked: bool,
    tiebreak_ms: i32,
    tiebreak_done: bool,
    tied_at_one_ms: i32,
    kings: [Option<EntityRef>; 2],
    listed_princess_towers: [Option<Vec<EntityRef>>; 2],
    touchdown: Option<Touchdown>,
}

impl LadderMatch {
    /// The six-argument constructor: under the Ladder row.
    pub fn new(
        random: &mut BattleRandom,
        records: &BattleRecords,
        arena_length: i32,
        decks: &[Vec<String>],
        player_words: &[i32],
        slot_flags: &[Vec<i32>],
        excluded_evolutions: &[Vec<String>],
    ) -> Built<Self> {
        Self::in_mode(
            random,
            records,
            arena_length,
            decks,
            player_words,
            slot_flags,
            excluded_evolutions,
            GAME_MODE,
        )
    }

    /// The seven-argument constructor: under a game mode row, whose timeline and start cooldown
    /// it runs. `arena_length` is the world tile map's length in units; the caller installs the
    /// match on the world.
    #[allow(clippy::too_many_arguments)]
    pub fn in_mode(
        random: &mut BattleRandom,
        records: &BattleRecords,
        arena_length: i32,
        decks: &[Vec<String>],
        player_words: &[i32],
        slot_flags: &[Vec<i32>],
        excluded_evolutions: &[Vec<String>],
        game_mode: &str,
    ) -> Built<Self> {
        let players = decks.len();
        Self::check_player_count(records, game_mode, players)?;
        check_argument(player_words.len() == players, || "a match has two players".into())?;
        check_argument(slot_flags.len() == players, || "a match has two decks of slot flags".into())?;
        check_argument(excluded_evolutions.len() == players, || {
            format!("a match has two sides' excluded evolutions, got {}", excluded_evolutions.len())
        })?;
        let timeline = Timeline::new(records.game_mode_timeline(game_mode)?);
        let max_mana = records.global_number("MAX_MANA")?;
        let mirror_level_offset = records.global_number(MIRROR_LEVEL_OFFSET)?;
        let start_cooldown_ticks = Self::start_cooldown_ticks(records, game_mode, players)?;
        let end_delay_ms = records.end_screen_delay_ms()?;
        records.check_win_conditions()?;
        let mut sides = Vec::new();
        let mut shuffle_draws = vec![0; players];
        // F5 (crafted 115636 MirrorDeck_Friendly): deck order, a held Mirror last (native 022554); no draw.
        let in_order = records.game_mode_deals_in_order(game_mode)?;
        for side in 0..players {
            let deck = records.mode_deck(game_mode, &decks[side])?;
            Self::check_slots(side as i32, &deck, &slot_flags[side], records)?;
            let starting = timeline.row().starting_elixir;
            let mut match_side = MatchSide::with_slot_flags(deck, starting, &slot_flags[side])?;
            let order = if in_order {
                DeckShuffle::in_order(match_side.deck())
            } else {
                // The caller label as the stored corpus dumps write it.
                let draw = random.next(SHUFFLE_BOUND, "LadderMatch.<init>:372");
                shuffle_draws[side] = draw;
                // i32 wrapping addition: an account word near the top wraps.
                DeckShuffle::order(match_side.deck(), draw.wrapping_add(player_words[side]))
            };
            match_side.hand.deal(&order);
            sides.push(match_side);
        }
        Ok(LadderMatch {
            game_mode: game_mode.to_owned(),
            timeline,
            max_mana,
            mirror_level_offset,
            excluded_evolutions: excluded_evolutions.to_vec(),
            start_cooldown_ticks,
            sides,
            shuffle_draws,
            end_delay_ms,
            best_of: false,
            arena_length,
            ended: false,
            end_timer_ms: 0,
            winner: 0,
            circle_ms: 0,
            last_ticked: false,
            tiebreak_ms: 0,
            tiebreak_done: false,
            tied_at_one_ms: 0,
            kings: [None, None],
            listed_princess_towers: [None, None],
            touchdown: None,
        })
    }

    pub fn max_mana(&self) -> i32 {
        self.max_mana
    }

    pub fn player_count(&self) -> i32 {
        self.sides.len() as i32
    }

    pub fn side(&self, side: i32) -> &MatchSide {
        &self.sides[side as usize]
    }

    pub fn side_mut(&mut self, side: i32) -> &mut MatchSide {
        &mut self.sides[side as usize]
    }

    pub fn shuffle_draw(&self, side: i32) -> i32 {
        self.shuffle_draws[side as usize]
    }

    pub fn excluded_evolutions(&self, side: i32) -> &[String] {
        &self.excluded_evolutions[side as usize]
    }

    pub fn end_timer_ms(&self) -> i32 {
        self.end_timer_ms
    }

    pub fn is_last_ticked(&self) -> bool {
        self.last_ticked
    }

    pub fn is_ended(&self) -> bool {
        self.ended
    }

    pub fn tiebreak_ms(&self) -> i32 {
        self.tiebreak_ms
    }

    pub fn winner(&self) -> i32 {
        self.winner
    }

    /// `kingVisit(king)`: the king's side earns its elixir; in TvT each player's own (123411 tick 500).
    pub fn king_visit(&mut self, king_side: i32) {
        let max_mana = self.max_mana;
        let side = &mut self.sides[king_side as usize];
        side.visit(&self.timeline, max_mana);
    }

    pub fn hide_deck(&mut self, side: i32) {
        self.sides[side as usize].hide_deck();
    }

    pub fn is_over(w: &mut impl LadderWorld) -> bool {
        Self::decided(w) && w.ladder().end_timer_ms >= w.ladder().end_delay()
    }

    pub fn before_commands(w: &mut impl LadderWorld) {
        if Self::decided(w) && !Self::tiebreaker_armed(w) && !w.ladder().best_of {
            Self::end(w);
        }
    }

    pub fn replaces_step<C, H: LadderHost<C>>(host: &mut H, battle: &mut Battle<C>) -> bool {
        if !Self::decided(host.world()) || !Self::tiebreaker_armed(host.world()) {
            return false;
        }
        Self::tiebreak_step(host, battle);
        true
    }

    fn tiebreak_step<C, H: LadderHost<C>>(host: &mut H, battle: &mut Battle<C>) {
        let w = host.world();
        let before = w.ladder().tiebreak_ms;
        w.ladder_mut().tiebreak_ms += 50;
        w.set_hits_held(true);
        w.ladder_mut().last_ticked = false;
        if before <= CLEARING_UNTIL_MS {
            if Self::clear_field(w) >= 1 {
                let ticked = battle.run_update(host);
                Self::after_update(host.world(), ticked);
            }
        } else if before >= DRAIN_FROM_MS {
            Self::drain_or_settle(w);
            // libg FUN_011d1784: a best-of drain runs on through a tie until a tower falls (native 053735).
            if Self::lowest_tower(w) < 1 || (Self::lowest_tied(w) && !w.ladder().best_of) {
                w.holder_cleanup();
                w.ladder_mut().tiebreak_done = true;
            }
        }
        host.world().tiebreak_step_end();
        battle.run_commands(host);
    }

    pub fn update(w: &mut impl LadderWorld, tick: i32) -> bool {
        let equal = Self::crowns(w, 0) == Self::crowns(w, 1);
        w.ladder_mut().timeline.set_crowns_equal(equal);
        let clock = w.ladder().clock_tick(tick);
        w.ladder_mut().timeline.advance(clock);
        for side in 0..2 {
            let king = Self::king(w, side);
            if w.ladder().touchdown.is_none() && w.hit_points(king).is_none_or(|hp| hp <= 0) {
                Self::circle(w, king);
            }
        }
        Self::touchdown_pass(w);
        if w.ladder().end_timer_ms >= 1 {
            w.ladder_mut().end_timer_ms += 50;
            if Self::decided(w) && w.ladder().end_timer_ms >= w.ladder().end_delay() {
                return false;
            }
        }
        Self::referee_pass(w);
        true
    }

    pub fn after_tick(w: &mut impl LadderWorld, ticked: bool) {
        Self::after_update(w, ticked);
        if Self::decided(w) && !Self::tiebreaker_armed(w) && !w.ladder().best_of {
            Self::end(w);
        }
    }

    fn after_update(w: &mut impl LadderWorld, ticked: bool) {
        w.ladder_mut().last_ticked = ticked;
        if ticked {
            let equal = Self::crowns(w, 0) == Self::crowns(w, 1);
            w.ladder_mut().timeline.set_crowns_equal(equal);
        }
    }
}
