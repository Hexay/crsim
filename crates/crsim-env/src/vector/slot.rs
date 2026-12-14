//! One battle of the vector: its env, its seed sequence and what its resets read.

use crate::fault::{self, EnvFault};
use crate::ladder::{LadderEnv, ResetArgs};
use crate::out::Out;
use crate::random::SplittableRandom;
use crate::schema::len::ACTIONS;
use crate::schema::{I_RESET, INFO_INTS, SEAT_INTS};

#[derive(Clone)]
pub struct Slot {
    pub env: LadderEnv,
    pub seeds: SplittableRandom,
    pub episode_seed: i32,
    pub args: ResetArgs,
    pub fault: Option<EnvFault>,
    pub(super) uncounted: bool,
}

/// The vector's arrays cut to one share of its battles.
pub(super) struct Lanes<'a> {
    pub slots: &'a mut [Slot],
    pub obs: &'a mut [i32],
    pub masks: &'a mut [u8],
    pub rewards: &'a mut [f32],
    pub dones: &'a mut [u8],
    pub infos: &'a mut [i32],
}

impl<'a> Lanes<'a> {
    pub fn split(self, n: usize) -> (Lanes<'a>, Lanes<'a>) {
        let (s0, s1) = self.slots.split_at_mut(n);
        let (o0, o1) = self.obs.split_at_mut(n * 2 * SEAT_INTS);
        let (m0, m1) = self.masks.split_at_mut(n * 2 * ACTIONS);
        let (r0, r1) = self.rewards.split_at_mut(n * 2);
        let (d0, d1) = self.dones.split_at_mut(n);
        let (i0, i1) = self.infos.split_at_mut(n * INFO_INTS);
        (
            Lanes { slots: s0, obs: o0, masks: m0, rewards: r0, dones: d0, infos: i0 },
            Lanes { slots: s1, obs: o1, masks: m1, rewards: r1, dones: d1, infos: i1 },
        )
    }

    pub fn lane(&mut self, i: usize) -> (&mut Slot, Out<'_>, &mut u8) {
        let out = Out {
            obs: &mut self.obs[i * 2 * SEAT_INTS..(i + 1) * 2 * SEAT_INTS],
            masks: &mut self.masks[i * 2 * ACTIONS..(i + 1) * 2 * ACTIONS],
            rewards: &mut self.rewards[i * 2..(i + 1) * 2],
            info: &mut self.infos[i * INFO_INTS..(i + 1) * INFO_INTS],
        };
        (&mut self.slots[i], out, &mut self.dones[i])
    }
}

pub(super) fn next_seed(seeds: &mut SplittableRandom, (min, max): (i32, i32)) -> i32 {
    if min == i32::MIN && max == i32::MAX {
        return seeds.next_int();
    }
    seeds.next_long_between(i64::from(min), i64::from(max) + 1) as i32
}

pub(super) fn reset_slot(slot: &mut Slot, out: &mut Out<'_>, done: &mut u8, seed: i32, auto: bool) {
    slot.fault = None;
    slot.episode_seed = seed;
    slot.args.seed = seed;
    let env = &mut slot.env;
    match fault::caught(|| env.reset(out, &slot.args)) {
        Ok(Ok(())) => {}
        Ok(Err(refused)) => fail_slot(slot, out, Box::new(refused)),
        Err(payload) => fail_slot(slot, out, payload),
    }
    if auto {
        out.info[I_RESET] = 1;
    }
    *done = u8::from(slot.env.done());
}

pub(super) fn step_slot(slot: &mut Slot, out: &mut Out<'_>, done: &mut u8, a0: i32, a1: i32, range: (i32, i32)) {
    if slot.env.done() {
        let seed = next_seed(&mut slot.seeds, range);
        reset_slot(slot, out, done, seed, true);
        return;
    }
    let env = &mut slot.env;
    if let Err(payload) = fault::caught(|| env.step(out, a0, a1)) {
        fail_slot(slot, out, payload);
    }
    *done = u8::from(slot.env.done());
}

pub(super) fn fail_slot(slot: &mut Slot, out: &mut Out<'_>, payload: Box<dyn std::any::Any + Send>) {
    slot.uncounted = true;
    let fault = EnvFault::of(&*payload, slot.env.fault_tick());
    slot.fault = Some(fault.clone());
    slot.env.fail(out, fault);
}
