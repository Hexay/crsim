//! `SearchEnv` over crsim-env's `Env`: the real schema-v4 observation and mask, and the seat's fork (the
//! enemy's unrun commands withdrawn, unseen enemy cards dealt from a card pool, random source reseeded).
//! No scripted policy reads an `Env`, so `rollout_action` waits: pair it with `Rollout::Wait` and a value net.

use std::sync::Arc;

use crsim_bot::rng::Rng;
use crsim_env::env::Env;
use crsim_env::schema::{H_CROWNS, H_CROWNS_ENEMY, H_TOWERS};

use crate::env::SearchEnv;

#[derive(Clone)]
pub struct EnvSearch {
    pub env: Env,
    /// The actions given this decision, stepped together by `step_decision`.
    pending: [i32; 2],
    /// Cards a determinization deals the enemy's unseen places from (a deck pool's cards).
    pool: Arc<Vec<String>>,
    /// Determinizations that fell back to shuffling the enemy's real unseen cards (the known leak).
    pub leak_fallbacks: u32,
}

impl EnvSearch {
    pub fn new(env: Env, pool: Arc<Vec<String>>) -> Self {
        EnvSearch { env, pending: [0, 0], pool, leak_fallbacks: 0 }
    }

    fn deal(&self, seat: i32, rng: &mut Rng) -> Option<Vec<String>> {
        let places = self.env.ladder().enemy_unseen_slots(seat).len();
        let kept = self.env.ladder().enemy_dealt(seat);
        let mut left: Vec<&String> = self.pool.iter().filter(|c| !kept.contains(c)).collect();
        if left.len() < places {
            return None;
        }
        Some((0..places).map(|_| left.swap_remove(rng.below(left.len() as u32) as usize).clone()).collect())
    }
}

/// tanh(2 x tower-hp-share lead + 0.5 x crown lead), the seat's view; the learner's `hand_value`.
pub fn hand_value(obs: &[i32]) -> f32 {
    let share = |base: usize| {
        let (mut hp, mut max) = (0.0f32, 0.0f32);
        for t in 0..3 {
            hp += obs[base + 2 * t].max(0) as f32;
            max += obs[base + 2 * t + 1].max(1) as f32;
        }
        hp / max
    };
    let crowns = (obs[H_CROWNS] - obs[H_CROWNS_ENEMY]) as f32;
    (2.0 * (share(H_TOWERS) - share(H_TOWERS + 6)) + 0.5 * crowns).tanh()
}

impl SearchEnv for EnvSearch {
    fn mask(&self, seat: i32, out: &mut [u8]) {
        self.env.mask(seat, out);
    }

    fn observe(&self, seat: i32, out: &mut [i32]) {
        self.env.observe(seat, out);
    }

    fn apply(&mut self, seat: i32, action: i32) {
        self.pending[seat as usize] = action;
    }

    fn step_decision(&mut self) {
        // A done env keeps its terminal buffers: a truncated fork is then scored as a leaf.
        if !self.env.done() {
            self.env.step(self.pending[0], self.pending[1]);
        }
        self.pending = [0, 0];
    }

    fn terminal(&mut self, seat: i32) -> Option<f32> {
        if self.env.ladder().truncated() || self.env.fault().is_some() {
            return None;
        }
        self.env.outcome().map(|r| r[seat as usize])
    }

    fn determinize(&mut self, seat: i32, seed: u64) {
        let mut rng = Rng::new(seed);
        let shuffle = Some(rng.next_u64() as i64);
        let reseed = Some(rng.next_u64() as i64);
        let dealt = self.deal(seat, &mut rng);
        // In place: `simulate` already forked this copy. A failed deal leaves it withdrawn at most, which the
        // fallback's own withdrawal repeats as a no-op.
        let dealt = match &dealt {
            Some(cards) => self.env.fork_determinized_in_place(seat, shuffle, Some((cards, None)), reseed).is_ok(),
            None => false,
        };
        if !dealt {
            self.leak_fallbacks += 1;
            self.env.fork_determinized_in_place(seat, shuffle, None, reseed).expect("a seat's fork");
        }
    }

    fn fallback_value(&mut self, seat: i32) -> f32 {
        hand_value(self.env.obs(seat))
    }

    fn rollout_action(&mut self, _seat: i32) -> i32 {
        0
    }
}
