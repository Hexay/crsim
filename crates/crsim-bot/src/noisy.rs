//! A human-like execution layer over any policy: each play lands `delay` ticks late and up to `jitter`
//! milli-tiles off target (uniform per axis). Comparing a deck's win rate with and without it measures how much
//! that deck rewards the exact, instant placement a bot gets for free.

use crate::game::{Deploy, Game};
use crate::policy::Policy;
use crate::rng::Rng;

pub struct Noisy {
    inner: Box<dyn Policy>,
    jitter: i32,
    delay: u32,
    held: Option<(u32, Deploy)>,
    rng: Rng,
}

impl Noisy {
    pub fn new(inner: Box<dyn Policy>, jitter: i32, delay: u32, seed: u64) -> Self {
        Noisy { inner, jitter, delay, held: None, rng: Rng::new(seed ^ 0x006E_6F69_7379) }
    }

    fn off(&mut self) -> i32 {
        if self.jitter > 0 { self.rng.range(-self.jitter, self.jitter + 1) } else { 0 }
    }
}

impl Policy for Noisy {
    fn act(&mut self, game: &Game, side: i32) -> Option<Deploy> {
        // Gotcha: the inner policy is still asked every tick; what it proposes while a play is held is dropped.
        let proposed = self.inner.act(game, side);
        if let Some((wait, d)) = self.held.as_mut() {
            if *wait == 0 {
                let d = *d;
                self.held = None;
                return Some(d);
            }
            *wait -= 1;
            return None;
        }
        let mut d = proposed?;
        d.x += self.off();
        d.y += self.off();
        if self.delay == 0 {
            return Some(d);
        }
        self.held = Some((self.delay - 1, d));
        None
    }
}
