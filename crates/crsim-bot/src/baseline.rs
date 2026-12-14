use crate::game::{Deploy, Game, TICKS_PER_SECOND};
use crate::policy::Policy;
use crate::rng::Rng;

pub struct Idle;

impl Policy for Idle {
    fn act(&mut self, _: &Game, _: i32) -> Option<Deploy> {
        None
    }
}

/// Plays a random affordable hand card at a random point on its own half, about once every `every` ticks.
pub struct RandomLegal {
    rng: Rng,
    every: u32,
}

impl RandomLegal {
    pub fn new(seed: u64) -> Self {
        RandomLegal { rng: Rng::new(seed), every: TICKS_PER_SECOND as u32 }
    }
}

impl Policy for RandomLegal {
    fn act(&mut self, game: &Game, side: i32) -> Option<Deploy> {
        if self.rng.below(self.every) != 0 {
            return None;
        }
        let elixir = game.free_elixir(side);
        let slots: Vec<i32> =
            (0..4).filter(|&s| game.playable(side, s).is_some_and(|c| c.cost <= elixir)).collect();
        if slots.is_empty() {
            return None;
        }
        let slot = slots[self.rng.below(slots.len() as u32) as usize];
        let (width, height) = game.arena_size();
        let x = self.rng.range(500, width - 500);
        let y = game.mirror_y(side, self.rng.range(500, height / 2 - 500));
        Some(Deploy { slot, x, y })
    }
}
