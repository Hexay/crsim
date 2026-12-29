//! One battle with its own buffers, for search and tools: `Clone` is the fork, and a step that
//! throws ends the episode on its fault as a vector's env would.

use std::sync::Arc;

use crate::fault::{self, EnvFault};
use crate::ladder::{LadderEnv, ResetArgs, Shared};
use crate::out::Buffers;
use crate::random::SplittableRandom;

#[derive(Clone)]
pub struct Env {
    ladder: LadderEnv,
    buffers: Buffers,
}

impl Env {
    pub fn new(shared: Arc<Shared>) -> Self {
        fault::quiet_panics();
        Env { ladder: LadderEnv::new(shared), buffers: Buffers::default() }
    }

    /// An env whose buffers are the ones `ladder` last wrote (a vector's rows of it).
    pub fn from_parts(ladder: LadderEnv, buffers: Buffers) -> Self {
        Env { ladder, buffers }
    }

    pub fn ladder(&self) -> &LadderEnv {
        &self.ladder
    }

    pub fn ladder_mut(&mut self) -> &mut LadderEnv {
        &mut self.ladder
    }

    pub fn buffers(&self) -> &Buffers {
        &self.buffers
    }

    /// An argument the checks refuse is `Err(String)`; a battle that fails to build ends on its fault.
    pub fn reset(&mut self, args: &ResetArgs) -> Result<(), String> {
        let Env { ladder, buffers } = self;
        match fault::caught(|| ladder.reset(&mut buffers.out(), args)) {
            Ok(checked) => checked,
            Err(payload) => {
                let fault = EnvFault::of(&*payload, ladder.fault_tick());
                ladder.fail(&mut buffers.out(), fault);
                Ok(())
            }
        }
    }

    /// One decision; a fault ends the episode (`fault()`, info `fault`).
    pub fn step(&mut self, action0: i32, action1: i32) -> Option<&EnvFault> {
        let Env { ladder, buffers } = self;
        let mut out = buffers.out();
        if let Err(payload) = fault::caught(|| ladder.step(&mut out, action0, action1)) {
            let fault = EnvFault::of(&*payload, ladder.fault_tick());
            ladder.fail(&mut out, fault);
        }
        self.ladder.fault()
    }

    pub fn observe(&self, seat: i32, out: &mut [i32]) {
        out.copy_from_slice(self.buffers.seat(seat));
    }

    pub fn mask(&self, seat: i32, out: &mut [u8]) {
        out.copy_from_slice(self.buffers.mask(seat));
    }

    pub fn obs(&self, seat: i32) -> &[i32] {
        self.buffers.seat(seat)
    }

    pub fn mask_of(&self, seat: i32) -> &[u8] {
        self.buffers.mask(seat)
    }

    pub fn rewards(&self) -> [f32; 2] {
        [self.buffers.rewards[0], self.buffers.rewards[1]]
    }

    pub fn info(&self) -> &[i32] {
        &self.buffers.info
    }

    pub fn done(&self) -> bool {
        self.ladder.done()
    }

    pub fn fault(&self) -> Option<&EnvFault> {
        self.ladder.fault()
    }

    /// Both seats' rewards once the episode is over (+1 won, -1 lost, 0 draw), else None.
    pub fn outcome(&self) -> Option<[f32; 2]> {
        self.done().then(|| self.rewards())
    }

    /// `fork(-1)`: a full copy, every command kept.
    pub fn fork(&self) -> Result<Env, String> {
        self.fork_as_seat(-1, None, None)
    }

    /// The seat's fork (enemy commands withdrawn), then determinized as VectorEnv.forkFrom does:
    /// with `unseen` the enemy's unseen places dealt those cards, else shuffled, from a
    /// `SplittableRandom(shuffle)`; `reseed` from `SplittableRandom(seed).nextInt()`.
    pub fn fork_as_seat(&self, seat: i32, shuffle: Option<i64>, reseed: Option<i64>) -> Result<Env, String> {
        self.fork_determinized(seat, shuffle, None, reseed)
    }

    pub fn fork_determinized(
        &self,
        seat: i32,
        shuffle: Option<i64>,
        unseen: Option<(&[String], Option<&[i32]>)>,
        reseed: Option<i64>,
    ) -> Result<Env, String> {
        let mut fork = Env { ladder: self.ladder.fork(seat)?, buffers: self.buffers.clone() };
        fork.determinize(seat, shuffle, unseen, reseed)?;
        Ok(fork)
    }

    /// `fork_determinized` turning this env itself into the fork, for a caller that owns a copy already (a
    /// search's simulation): one deep copy fewer. On `Err` the env is withdrawn at most, as a retry expects.
    pub fn fork_determinized_in_place(
        &mut self,
        seat: i32,
        shuffle: Option<i64>,
        unseen: Option<(&[String], Option<&[i32]>)>,
        reseed: Option<i64>,
    ) -> Result<(), String> {
        self.ladder.fork_in_place(seat)?;
        self.determinize(seat, shuffle, unseen, reseed)
    }

    fn determinize(
        &mut self,
        seat: i32,
        shuffle: Option<i64>,
        unseen: Option<(&[String], Option<&[i32]>)>,
        reseed: Option<i64>,
    ) -> Result<(), String> {
        if let Some(state) = shuffle {
            if seat < 0 {
                return Err("only a seat's fork is dealt or shuffled".to_owned());
            }
            let mut random = SplittableRandom::new(state);
            if let Some((cards, slots)) = unseen {
                self.ladder.deal_unseen_enemy_cards(seat, cards, slots, &mut random)?;
            }
            self.ladder.shuffle_unseen_enemy_cards(seat, &mut random);
        }
        if let Some(state) = reseed {
            self.ladder.reseed(SplittableRandom::new(state).next_int());
        }
        Ok(())
    }
}
