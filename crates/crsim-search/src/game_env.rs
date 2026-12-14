//! `SearchEnv` over crsim-bot's `Game`, the stand-in until crsim-env lands. Test-only in two ways:
//! the observation is a minimal schema-v4-shaped one (`game_obs`), and the mask opens every tile of an open
//! slot (mask rule 1: the placement search moves a drop to a legal tile) and never an ability.
//! Known leak: a fork keeps the enemy's given-but-unrun plays (Game exposes no withdraw).

use std::sync::Arc;

use crsim_bot::belief;
use crsim_bot::deckinfo::{self, DeckInfo};
use crsim_bot::eval;
use crsim_bot::game::{Deploy, Game};
use crsim_bot::heuristic::{Heuristic, Knobs};
use crsim_bot::policy::Policy;
use crsim_bot::rng::Rng;
use crsim_core::battle::unit::player_commands::Refusal;

use crate::actions::{self, ENV_ACTIONS, FIRST_ABILITY, HAND_SLOTS, TILES};
use crate::env::SearchEnv;
use crate::game_obs;

/// Ticks per decision, as the env's default.
pub const DECISION_TICKS: i32 = 5;
/// eval::score milli-towers that map to tanh(1) in `fallback_value`.
const SCORE_SCALE: f32 = 2000.0;

#[derive(Clone)]
pub struct GameEnv {
    pub game: Game,
    deck: Option<Arc<DeckInfo>>,
    rollout: Knobs,
    /// Plays the battle refused at their giving, per seat: a mask bug if a masked-open action lands here.
    pub refused: [u32; 2],
}

impl GameEnv {
    pub fn new(game: Game) -> Self {
        GameEnv { game, deck: None, rollout: Knobs::all(), refused: [0, 0] }
    }

    fn deck(&mut self) -> Arc<DeckInfo> {
        deckinfo::current(&mut self.deck, &self.game)
    }

    fn open_slot(&self, seat: i32, slot: i32) -> bool {
        let g = &self.game;
        let started = g.battle.ladder().is_some_and(|m| g.tick() >= m.start_cooldown_ticks);
        started && !g.decided() && g.playable(seat, slot).is_some_and(|c| c.cost <= g.free_elixir(seat))
    }

    fn env_action_of(&self, seat: i32, d: Deploy) -> i32 {
        let (w, h) = self.game.arena_size();
        let (col, row) = actions::world_to_tile(seat, d.x, d.y, w, h);
        actions::play(d.slot, col, row)
    }
}

impl SearchEnv for GameEnv {
    fn mask(&self, seat: i32, out: &mut [u8]) {
        assert_eq!(out.len(), ENV_ACTIONS);
        out.fill(0);
        out[0] = 1;
        for slot in 0..HAND_SLOTS {
            if self.open_slot(seat, slot as i32) {
                out[1 + slot * TILES..1 + (slot + 1) * TILES].fill(1);
            }
        }
    }

    fn observe(&self, seat: i32, out: &mut [i32]) {
        game_obs::write(&self.game, seat, DECISION_TICKS, out);
    }

    fn apply(&mut self, seat: i32, action: i32) {
        if action == 0 {
            return;
        }
        assert!(action < FIRST_ABILITY, "GameEnv offers no ability action ({action})");
        let (slot, tile) = ((action - 1) / TILES as i32, (action - 1) % TILES as i32);
        let (w, h) = self.game.arena_size();
        let (x, y) = actions::tile_centre_world(seat, tile, w, h);
        if self.game.deploy(seat, Deploy { slot, x, y }).refusal != Refusal::None {
            self.refused[seat as usize] += 1;
        }
    }

    fn step_decision(&mut self) {
        for _ in 0..DECISION_TICKS {
            if self.game.is_over() {
                return;
            }
            self.game.step();
        }
    }

    fn terminal(&mut self, seat: i32) -> Option<f32> {
        let over = self.game.is_over();
        if !over && !self.game.decided() {
            return None;
        }
        let winner = self.game.winner();
        match winner {
            w if w == seat => Some(1.0),
            w if w >= 0 => Some(-1.0),
            _ if over => Some(0.0),
            _ => None,
        }
    }

    fn determinize(&mut self, seat: i32, seed: u64) {
        let mut rng = Rng::new(seed);
        belief::determinize(&mut self.game, 1 - seat, &mut rng);
        self.game.battle.world.restore_random(rng.next_u64() as i32);
    }

    fn fallback_value(&mut self, seat: i32) -> f32 {
        let deck = self.deck();
        let score = eval::score(&mut self.game, seat, &deck.values, eval::WASTE_PER_ELIXIR);
        (score as f32 / SCORE_SCALE).tanh()
    }

    fn rollout_action(&mut self, seat: i32) -> i32 {
        let deck = self.deck();
        let mut h = Heuristic::new(self.rollout, belief::Info::Perfect).with_deck(deck);
        match h.act(&self.game, seat) {
            Some(d) if self.open_slot(seat, d.slot) => self.env_action_of(seat, d),
            _ => 0,
        }
    }
}
