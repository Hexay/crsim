//! N Ladder battles stepped together into contiguous arrays (viewable as numpy arrays), each
//! thread taking a contiguous share; a done or faulted battle resets on its next step from its
//! own seed sequence. Arrays never move after construction.

mod args;
mod fork;
pub mod meta;
mod replays;
mod slot;

pub use fork::ForkDeal;
pub use slot::Slot;
use slot::{Lanes, reset_slot, step_slot};

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::fault::{self, EnvFault};
use crate::ladder::{LadderEnv, ResetArgs, Shared};
use crate::out::Out;
use crate::random::SplittableRandom;
use crate::schema::len::ACTIONS;
use crate::schema::{INFO_INTS, SEAT_INTS};

pub struct VecEnv {
    shared: Arc<Shared>,
    slots: Vec<Slot>,
    threads: usize,
    pool: Option<rayon::ThreadPool>,
    pub obs: Vec<i32>,
    pub masks: Vec<u8>,
    pub actions: Vec<i32>,
    pub rewards: Vec<f32>,
    pub dones: Vec<u8>,
    pub infos: Vec<i32>,
    fault_counts: BTreeMap<String, i32>,
    autoreset: bool,
    autoreset_seed_min: i32,
    autoreset_seed_max: i32,
    started: bool,
    lookahead_reseed: Option<SplittableRandom>,
}

impl VecEnv {
    pub fn new(shared: Arc<Shared>, count: usize, threads: usize) -> Result<Self, String> {
        if count < 1 {
            return Err(format!("a vector of at least one environment, got {count}"));
        }
        if threads < 1 {
            return Err(format!("at least one thread, got {threads}"));
        }
        fault::quiet_panics();
        let threads = threads.min(count);
        let pool = if threads == 1 {
            None
        } else {
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .thread_name(|t| format!("crsim-env-{t}"))
                .build()
                .map_err(|e| e.to_string())?;
            Some(pool)
        };
        let empty = ResetArgs { seed: 0, decks: Default::default(), slots: [vec![0; 8], vec![0; 8]], setups: Default::default() };
        let slots = (0..count)
            .map(|i| Slot {
                env: LadderEnv::new(shared.clone()),
                seeds: SplittableRandom::new(i as i64),
                episode_seed: 0,
                args: empty.clone(),
                fault: None,
                uncounted: false,
            })
            .collect();
        Ok(VecEnv {
            shared,
            slots,
            threads,
            pool,
            obs: vec![0; count * 2 * SEAT_INTS],
            masks: vec![0; count * 2 * ACTIONS],
            actions: vec![0; count * 2],
            rewards: vec![0.0; count * 2],
            dones: vec![0; count],
            infos: vec![0; count * INFO_INTS],
            fault_counts: BTreeMap::new(),
            autoreset: true,
            autoreset_seed_min: i32::MIN,
            autoreset_seed_max: i32::MAX,
            started: false,
            lookahead_reseed: None,
        })
    }

    pub fn shared(&self) -> &Arc<Shared> {
        &self.shared
    }

    pub fn count(&self) -> usize {
        self.slots.len()
    }

    pub fn threads(&self) -> usize {
        self.threads
    }

    pub fn env(&self, index: usize) -> &LadderEnv {
        &self.slots[index].env
    }

    pub fn slot(&self, index: usize) -> &Slot {
        &self.slots[index]
    }

    pub fn set_autoreset(&mut self, autoreset: bool) {
        self.autoreset = autoreset;
    }

    pub fn set_autoreset_seeds(&mut self, min: i32, max: i32) -> Result<(), String> {
        if min > max {
            return Err(format!("an autoreset seed range from {min} to {max} holds no seed"));
        }
        self.autoreset_seed_min = min;
        self.autoreset_seed_max = max;
        Ok(())
    }

    pub fn autoreset_seeds(&self) -> (i32, i32) {
        (self.autoreset_seed_min, self.autoreset_seed_max)
    }

    pub fn episode_seed(&self, index: usize) -> i32 {
        self.slots[index].episode_seed
    }

    pub fn fault(&self, index: usize) -> Option<&EnvFault> {
        self.slots[index].fault.as_ref()
    }

    pub fn fault_counts(&self) -> &BTreeMap<String, i32> {
        &self.fault_counts
    }

    pub fn set_lookahead_reseed(&mut self, seed: Option<i64>) {
        self.lookahead_reseed = seed.map(SplittableRandom::new);
    }

    /// Resets every battle: `seeds[i]` seeds battle i and its autoreset sequence.
    pub fn reset(&mut self, seeds: &[i32], args: Vec<ResetArgs>) -> Result<(), String> {
        let count = self.count();
        if seeds.len() != count || args.len() != count {
            return Err(format!("{count} seeds and setups are needed, got {} and {}", seeds.len(), args.len()));
        }
        let probe = &self.slots[0].env;
        for (i, a) in args.iter().enumerate() {
            for side in 0..2 {
                let named = |e: String| format!("environment {i}, side {side}: {e}");
                probe.check_deck(&a.decks[side], &a.slots[side]).map_err(named)?;
                probe.check_setup(&a.decks[side], a.setups[side].as_ref()).map_err(named)?;
            }
        }
        for (i, (slot, a)) in self.slots.iter_mut().zip(args).enumerate() {
            slot.seeds = SplittableRandom::new(i64::from(seeds[i]));
            slot.args = a;
        }
        self.run(|i, slot, out, done, _| reset_slot(slot, out, done, seeds[i], false));
        self.count_faults();
        self.started = true;
        Ok(())
    }

    pub fn reset_env(&mut self, index: usize, seed: i32) -> Result<(), String> {
        if !self.started {
            return Err("reset the whole vector first, which gives the decks".to_owned());
        }
        let lanes = self.lanes();
        let (_, mut lanes) = lanes.split(index);
        let (slot, mut out, done) = lanes.lane(0);
        slot.seeds = SplittableRandom::new(i64::from(seed));
        reset_slot(slot, &mut out, done, seed, false);
        self.count_faults();
        Ok(())
    }

    /// Steps every battle on `actions` (seat 0's then seat 1's per battle).
    pub fn step(&mut self) -> Result<(), String> {
        if !self.started {
            return Err("reset before the first step".to_owned());
        }
        if !self.autoreset
            && let Some(i) = self.dones.iter().position(|&d| d != 0)
        {
            return Err(format!("environment {i} is done and autoreset is off: reset it before stepping"));
        }
        let range = self.autoreset_seeds();
        let actions = std::mem::take(&mut self.actions);
        self.run(|i, slot, out, done, _| step_slot(slot, out, done, actions[2 * i], actions[2 * i + 1], range));
        self.actions = actions;
        self.count_faults();
        Ok(())
    }

    fn lanes(&mut self) -> Lanes<'_> {
        Lanes {
            slots: &mut self.slots,
            obs: &mut self.obs,
            masks: &mut self.masks,
            rewards: &mut self.rewards,
            dones: &mut self.dones,
            infos: &mut self.infos,
        }
    }

    /// Runs `task` on every battle, each thread over a contiguous share.
    fn run<F>(&mut self, task: F)
    where
        F: Fn(usize, &mut Slot, &mut Out<'_>, &mut u8, ()) + Sync,
    {
        let count = self.count();
        let threads = self.threads;
        let pool = self.pool.take();
        let mut rest = self.lanes();
        let mut shares = Vec::with_capacity(threads);
        let mut from = 0;
        for t in 0..threads {
            let to = count * (t + 1) / threads;
            let (share, tail) = rest.split(to - from);
            shares.push((from, share));
            rest = tail;
            from = to;
        }
        let run_share = |(from, mut share): (usize, Lanes<'_>)| {
            for i in 0..share.slots.len() {
                let (slot, mut out, done) = share.lane(i);
                task(from + i, slot, &mut out, done, ());
            }
        };
        match &pool {
            None => shares.into_iter().for_each(run_share),
            Some(pool) => pool.scope(|s| {
                for share in shares {
                    let run_share = &run_share;
                    s.spawn(move |_| run_share(share));
                }
            }),
        }
        self.pool = pool;
    }

    /// Runs `n` independent requests on the pool, in any order; results in request order.
    fn map<T: Send>(&self, n: usize, task: impl Fn(usize) -> T + Sync + Send) -> Vec<T> {
        use rayon::prelude::*;
        match &self.pool {
            None => (0..n).map(task).collect(),
            Some(pool) => pool.install(|| (0..n).into_par_iter().map(task).collect()),
        }
    }

    fn count_faults(&mut self) {
        for slot in &mut self.slots {
            if slot.uncounted {
                slot.uncounted = false;
                let signature = slot.fault.as_ref().expect("a counted fault").signature.clone();
                *self.fault_counts.entry(signature).or_insert(0) += 1;
            }
        }
    }
}
