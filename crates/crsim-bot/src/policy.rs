use crsim_core::battle::unit::player_commands::Giving;

use crate::game::{Deploy, Game};

/// A bot for one side. Called once per tick; `None` waits.
pub trait Policy: Send {
    fn act(&mut self, game: &Game, side: i32) -> Option<Deploy>;
}

/// Builds a fresh policy for one game from a per-game seed.
pub type Factory = dyn Fn(u64) -> Box<dyn Policy> + Sync;

/// One tick: each side's policy acts while the match is undecided, its play given; then the battle steps.
pub fn play_tick(game: &mut Game, policies: [&mut dyn Policy; 2], mut on_play: impl FnMut(i32, &Giving)) {
    for (side, policy) in (0..).zip(policies) {
        if game.decided() {
            break;
        }
        if let Some(d) = policy.act(game, side) {
            let given = game.deploy(side, d);
            on_play(side, &given);
        }
    }
    game.step();
}
