//! A run that counts: what its counter stands at, for the state stream.

pub trait CountingRun {
    fn counter(&self) -> i64;
}
