//! Client 17.456's second drain of the tick, after the post-game-object pending pass
//! ("Late drain"). Native-derived: the evo Skeleton Army spectrals
//! (offB-27/29/30/31/33, offA-15) and the MiniPekka hero heal (craft HM2).

use crate::battle::unit::battle_world::BattleWorld;

use super::{drain_typed_hits, QueuedHit};

/// Drains what the pending pass queued after the tick's drain, recording its reach when asked.
pub fn late_drain(w: &mut BattleWorld) {
    if let Some(mut seen) = w.hits.late_reach.take() {
        seen.extend(w.hits.queued_hits.iter().map(|hit| label(w, hit)));
        w.hits.late_reach = Some(seen);
    }
    drain_typed_hits(w);
    w.hits.late_drained_tick = Some(w.tick);
}

fn label(w: &BattleWorld, hit: &QueuedHit) -> String {
    let (kind, entity) = match hit {
        QueuedHit::ActionHeal(h) => ("heal", Some(h.owner)),
        QueuedHit::ActionKill(k) => ("kill", Some(k.target)),
        other => return format!("{other:?}").split('(').next().unwrap_or("hit").to_owned(),
    };
    let name = entity.and_then(|e| w.as_we(e)).map_or("?", |e| e.data.name.as_str());
    format!("{kind} {name}")
}
