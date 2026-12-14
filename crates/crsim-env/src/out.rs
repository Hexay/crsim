//! The buffers an env writes a decision into: both seats' observations and masks, rewards, info.
//! `Out` borrows them (a VecEnv's slice of its arrays); `Buffers` owns one env's.

use crate::schema::len::ACTIONS;
use crate::schema::{INFO_INTS, SEAT_INTS};

pub struct Out<'a> {
    pub obs: &'a mut [i32],
    pub masks: &'a mut [u8],
    pub rewards: &'a mut [f32],
    pub info: &'a mut [i32],
}

impl Out<'_> {
    pub fn seat(&mut self, seat: i32) -> &mut [i32] {
        let at = seat as usize * SEAT_INTS;
        &mut self.obs[at..at + SEAT_INTS]
    }

    pub fn mask(&mut self, seat: i32) -> &mut [u8] {
        let at = seat as usize * ACTIONS;
        &mut self.masks[at..at + ACTIONS]
    }

    pub fn open(&self, seat: i32, action: i32) -> bool {
        self.masks[seat as usize * ACTIONS + action as usize] != 0
    }

    /// BufferedEnv.clear: every buffer zeroed.
    pub fn clear(&mut self) {
        self.obs.fill(0);
        self.masks.fill(0);
        self.rewards.fill(0.0);
        self.info.fill(0);
    }

    pub fn copy_from(&mut self, from: &Buffers) {
        self.obs.copy_from_slice(&from.obs);
        self.masks.copy_from_slice(&from.masks);
        self.rewards.copy_from_slice(&from.rewards);
        self.info.copy_from_slice(&from.info);
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Buffers {
    pub obs: Vec<i32>,
    pub masks: Vec<u8>,
    pub rewards: Vec<f32>,
    pub info: Vec<i32>,
}

impl Default for Buffers {
    fn default() -> Self {
        Buffers {
            obs: vec![0; 2 * SEAT_INTS],
            masks: vec![0; 2 * ACTIONS],
            rewards: vec![0.0; 2],
            info: vec![0; INFO_INTS],
        }
    }
}

impl Buffers {
    pub fn out(&mut self) -> Out<'_> {
        Out { obs: &mut self.obs, masks: &mut self.masks, rewards: &mut self.rewards, info: &mut self.info }
    }

    pub fn seat(&self, seat: i32) -> &[i32] {
        let at = seat as usize * SEAT_INTS;
        &self.obs[at..at + SEAT_INTS]
    }

    pub fn mask(&self, seat: i32) -> &[u8] {
        let at = seat as usize * ACTIONS;
        &self.masks[at..at + ACTIONS]
    }

    pub fn copy_from(&mut self, from: &Out<'_>) {
        self.obs.copy_from_slice(from.obs);
        self.masks.copy_from_slice(from.masks);
        self.rewards.copy_from_slice(from.rewards);
        self.info.copy_from_slice(from.info);
    }
}
