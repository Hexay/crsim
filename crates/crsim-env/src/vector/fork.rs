//! Forks of one battle moved into a vector's slots, and lookahead: a seat's fork played a few
//! ticks ahead on one action, its observation and info handed back.

use crate::env::Env;
use crate::fault::{self, EnvFault};
use crate::ladder::LadderEnv;
use crate::out::Buffers;
use crate::random::SplittableRandom;
use crate::schema::{I_FAULT, INFO_INTS, SEAT_INTS, WAIT};

use super::VecEnv;

/// What each target of `fork_from` is dealt: per target a shuffle seed, the cards for the unseen
/// places and their slot flags, and a battle reseed. `None` for a field leaves it out for all.
#[derive(Clone, Debug, Default)]
pub struct ForkDeal {
    pub shuffles: Option<Vec<i64>>,
    pub cards: Option<Vec<Vec<String>>>,
    pub card_slots: Option<Vec<Vec<i32>>>,
    pub seeds: Option<Vec<i64>>,
}

impl VecEnv {
    pub(super) fn running(&self, index: usize) -> Result<&LadderEnv, String> {
        let env = &self.slots.get(index).ok_or_else(|| format!("no environment {index} in {}", self.count()))?.env;
        Ok(env)
    }

    /// Battle `index` as a standalone Env: a clone of its LadderEnv with its rows of the arrays.
    pub fn env_of(&self, index: usize) -> Result<Env, String> {
        Ok(Env::from_parts(self.running(index)?.clone(), self.source_buffers(index)))
    }

    fn source_buffers(&self, index: usize) -> Buffers {
        let mut b = Buffers::default();
        b.obs.copy_from_slice(&self.obs[index * 2 * SEAT_INTS..(index + 1) * 2 * SEAT_INTS]);
        let m = b.masks.len();
        b.masks.copy_from_slice(&self.masks[index * m..(index + 1) * m]);
        b.rewards.copy_from_slice(&self.rewards[index * 2..(index + 1) * 2]);
        b.info.copy_from_slice(&self.infos[index * INFO_INTS..(index + 1) * INFO_INTS]);
        b
    }

    /// `forkFrom(source, sourceIndex, seat, targets, shuffles, seeds, cards, cardSlots)`;
    /// `source` None is this vector.
    pub fn fork_from(
        &mut self,
        source: Option<&VecEnv>,
        source_index: usize,
        seat: i32,
        targets: &[usize],
        deal: &ForkDeal,
    ) -> Result<(), String> {
        let n = targets.len();
        let len_ok = |v: Option<usize>| v.is_none_or(|l| l == n);
        if deal.shuffles.is_some() && (seat == -1 || !len_ok(deal.shuffles.as_ref().map(Vec::len))) {
            return Err("a shuffle seed for each target of a seat's fork".to_owned());
        }
        if deal.cards.is_some() && (deal.shuffles.is_none() || !len_ok(deal.cards.as_ref().map(Vec::len))) {
            return Err("cards for each target of a seat's fork, which deals them with its shuffle seed".to_owned());
        }
        if deal.card_slots.is_some() && (deal.cards.is_none() || !len_ok(deal.card_slots.as_ref().map(Vec::len))) {
            return Err("slot flags for each target's cards".to_owned());
        }
        let seeds_ok = match &deal.seeds {
            None => seat == -1,
            Some(s) => s.len() == n,
        };
        if !seeds_ok {
            return Err("a random seed for each target: a seat's fork does not draw the battle's own numbers".to_owned());
        }
        let from_vec = source.unwrap_or(self);
        if !std::sync::Arc::ptr_eq(&from_vec.shared.tables, &self.shared.tables) {
            return Err("a fork moves between Ladder vectors on the same tables".to_owned());
        }
        let from = from_vec.running(source_index)?;
        if from.done() {
            return Err(format!("environment {source_index} is not running"));
        }
        for &target in targets {
            if target >= self.count() {
                return Err(format!("no environment {target} in {}", self.count()));
            }
            if source.is_none() && target == source_index {
                return Err("a fork is not put into its own source".to_owned());
            }
        }
        let buffers = from_vec.source_buffers(source_index);
        let source_slot = from_vec.slots[source_index].clone_meta();
        let forks: Vec<Result<LadderEnv, String>> = self.map(n, |r| {
            let mut fork = from.fork(seat)?;
            if let Some(shuffles) = &deal.shuffles {
                let mut random = SplittableRandom::new(shuffles[r]);
                if let Some(cards) = &deal.cards {
                    let slots = deal.card_slots.as_ref().map(|s| s[r].as_slice());
                    fork.deal_unseen_enemy_cards(seat, &cards[r], slots, &mut random)?;
                }
                fork.shuffle_unseen_enemy_cards(seat, &mut random);
            }
            if let Some(seeds) = &deal.seeds {
                fork.reseed(SplittableRandom::new(seeds[r]).next_int());
            }
            Ok(fork)
        });
        let forks = forks.into_iter().collect::<Result<Vec<_>, _>>()?;
        for (&target, fork) in targets.iter().zip(forks) {
            self.copy_buffers_into(target, &buffers);
            let slot = &mut self.slots[target];
            slot.env = fork;
            slot.fault = None;
            slot.uncounted = false;
            slot.episode_seed = source_slot.0;
            slot.args = source_slot.1.clone();
            self.dones[target] = 0;
        }
        self.started = true;
        Ok(())
    }

    pub(super) fn copy_buffers_into(&mut self, target: usize, b: &Buffers) {
        self.obs[target * 2 * SEAT_INTS..(target + 1) * 2 * SEAT_INTS].copy_from_slice(&b.obs);
        let m = b.masks.len();
        self.masks[target * m..(target + 1) * m].copy_from_slice(&b.masks);
        self.rewards[target * 2..(target + 1) * 2].copy_from_slice(&b.rewards);
        self.infos[target * INFO_INTS..(target + 1) * INFO_INTS].copy_from_slice(&b.info);
    }

    /// Per request (battle, seat, action): the seat's fork steps the action then waits until
    /// `horizon_ticks` have passed or the match ends; out is its seat observation then info, a
    /// faulted request all zeros but the fault code.
    pub fn lookahead(&mut self, indices: &[usize], seats: &[i32], actions: &[i32], horizon_ticks: i32) -> Result<Vec<i32>, String> {
        let count = indices.len();
        if seats.len() != count || actions.len() != count {
            return Err(format!(
                "one seat and one action a request: {count} environments, {} seats, {} actions",
                seats.len(),
                actions.len()
            ));
        }
        if horizon_ticks < 1 {
            return Err(format!("a horizon of at least one tick, got {horizon_ticks}"));
        }
        for (r, &index) in indices.iter().enumerate() {
            let env = self.running(index)?;
            if seats[r] != 0 && seats[r] != 1 {
                return Err(format!("a seat is 0 or 1, got {}", seats[r]));
            }
            if env.done() {
                return Err(format!("environment {index} is done"));
            }
        }
        // A fresh random state for each request's fork, drawn in the vector's own order.
        let reseed: Option<Vec<i32>> = self.lookahead_reseed.as_mut().map(|r| (0..count).map(|_| r.next_int()).collect());
        let stride = SEAT_INTS + INFO_INTS;
        let rows = self.map(count, |r| {
            let (index, seat, action) = (indices[r], seats[r], actions[r]);
            let mut buffers = self.source_buffers(index);
            let mut row = vec![0; stride];
            let ran = fault::caught(|| {
                let mut fork = self.slots[index].env.fork(seat).unwrap_or_else(|e| fault::env_error(e));
                if let Some(reseed) = &reseed {
                    fork.reseed(reseed[r]);
                }
                let until = fork.tick() + horizon_ticks;
                let mut out = buffers.out();
                let (a0, a1) = if seat == 0 { (action, WAIT) } else { (WAIT, action) };
                fork.step(&mut out, a0, a1);
                while !fork.done() && fork.tick() < until {
                    fork.step(&mut out, WAIT, WAIT);
                }
            });
            match ran {
                Ok(()) => {
                    row[..SEAT_INTS].copy_from_slice(buffers.seat(seat));
                    row[SEAT_INTS..].copy_from_slice(&buffers.info);
                }
                Err(payload) => row[SEAT_INTS + I_FAULT] = EnvFault::of(&*payload, -1).kind.code(),
            }
            row
        });
        Ok(rows.concat())
    }
}

impl super::Slot {
    fn clone_meta(&self) -> (i32, crate::ladder::ResetArgs) {
        (self.episode_seed, self.args.clone())
    }
}
