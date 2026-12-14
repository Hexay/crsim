//! An opponent model learned from real replays: count tables drive the opponent inside planner rollouts,
//! scenario matching predicts its next response at the root.

pub mod features;
pub mod policy;
pub mod record;
pub mod scenario;
pub mod situation;
pub mod tables;

/// The evaluation split: a replay file is held out when its name's FNV-1a hash is 0 mod 5.
pub fn held_out(file: &str) -> bool {
    file.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3)) % 5 == 0
}
