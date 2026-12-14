//! A battle's state digest, for comparing two runs over a replay set battle by battle: the tick, the
//! rng, each side's elixir, and every live entity's id, side and position (plus name and hit points for
//! towers and characters).
//! A digest names no player: it hashes simulator state only.

use sha2::{Digest, Sha256};

use crsim_core::battle::r#match::ladder_match::LadderWorld;
use crsim_core::battle::unit::battle_world::Slot;
use crsim_core::battle::unit::standard1v1_battle::Standard1v1Battle;

/// Ticks between timeline digests: a walk line's `tl[0]` is the start state, `tl[k]` the state after tick
/// `k * EVERY`.
pub const EVERY: i32 = 500;

/// The state's digest, 16 hex digits.
pub fn state(battle: &Standard1v1Battle) -> String {
    let w = &battle.world;
    let mut text = format!("t{} r{}", battle.battle.tick(), w.random.state());
    if let Some(ladder) = battle.ladder() {
        for side in 0..ladder.player_count() {
            text += &format!(" e{}", ladder.side(side).elixir);
        }
    }
    for e in w.live() {
        let id = w.entity_id(e);
        text += &match w.slot(e) {
            Slot::Tower(_) | Slot::Character(_) => {
                let (x, y) = w.position(e);
                format!(" {id}:{}:{}@{x},{y}:{}", w.name(e), w.side(e), w.hit_points(e).unwrap_or(-1))
            }
            Slot::Projectile(p) => format!(" {id}:p{}@{},{}", p.side, p.x, p.y),
            Slot::AreaEffect(a) => format!(" {id}:a{}@{},{}", a.side, a.x, a.y),
            Slot::ActionOwner(_) => format!(" {id}:o"),
        };
    }
    hex(&Sha256::digest(text.as_bytes())[..8])
}

/// A timeline entry: the state digest's first 8 hex digits.
pub fn short(battle: &Standard1v1Battle) -> String {
    state(battle)[..8].to_owned()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
