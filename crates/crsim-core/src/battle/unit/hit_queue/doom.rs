//! The doom total (native hp comp +0x28) a travelling hit tests.

use std::collections::BTreeSet;

use crate::battle::data::client_17_456;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

use super::{entity_of, QueuedHit};

/// libg Projectile_travellingHit 0x12b5ef8 queues a hit on a 2v2 partner king on the pool primary and tests its doom.
pub fn queued_kill(w: &BattleWorld, entity: EntityRef) -> bool {
    let entity = w.pool_primary(entity).unwrap_or(entity);
    let hit_points = w.we(entity).hit_points.as_ref().expect("a travelling hit's target has hit points");
    queued_total(w, entity) >= hit_points.hit_points.wrapping_add(hit_points.shield)
}

/// The damage queued against `entity` that counts toward its doom (native hp comp +0x28).
pub fn queued_total(w: &BattleWorld, entity: EntityRef) -> i32 {
    let carried = w.hits.doom_carry.get(&entity).copied().unwrap_or(0);
    let start = w.hits.queued_total_starts.get(&entity).copied().unwrap_or(0);
    let start = usize::try_from(start).expect("a queue index");
    let buffs_doom = buffs_doom(w);
    w.hits.queued_hits[start..]
        .iter()
        .filter_map(|hit| dooms(w, hit, buffs_doom))
        .filter(|&(target, _)| target == entity)
        .fold(carried, |queued, (_, damage)| queued.wrapping_add(damage))
}

fn buffs_doom(w: &BattleWorld) -> bool {
    // 17.456: the doom total (hp comp +0x28) grows only via 0x12fc64c/0x12fc714; BuffInstance_queueHit 0x13031ec
    // goes straight to HitQueue_push, so buff hits don't doom (native Q025410).
    !client_17_456::plays(w.records().tables().version())
}

/// The entity a queued hit adds to the doom total of, and how much.
fn dooms(w: &BattleWorld, hit: &QueuedHit, buffs_doom: bool) -> Option<(EntityRef, i32)> {
    match hit {
        QueuedHit::Travelling(t) => Some((w.pool_primary(t.target).unwrap_or(t.target), t.damage)),
        QueuedHit::Direct(d) => entity_of(w, d.target).map(|e| (e, d.damage)),
        QueuedHit::Area(a) => Some((a.victim, a.damage)),
        QueuedHit::Tether(t) => Some((t.victim, t.damage)),
        QueuedHit::CarriedPush(p) => entity_of(w, p.target).map(|e| (e, p.damage)),
        QueuedHit::ProjectileArea(s) => Some((s.victim, s.damage)),
        QueuedHit::Buff(b) if buffs_doom => Some((b.target, b.damage)),
        QueuedHit::KamikazeDrain(d) => Some((d.unit, d.damage)),
        QueuedHit::Capture(c) => Some((c.unit, c.damage)),
        QueuedHit::Projectile(p) => Some((p.target, p.damage)),
        // A damage-taking action's hit adds nothing: its amount is worked out only at the drain.
        _ => None,
    }
}

/// Before a drain: every queued target's doom total as it stands, kept until a hit of the drain reaches
/// HitpointComp_applyHit (`HitQueue::doom_zeroed`) or the target's next hp visit.
pub fn doom_carry_at_drain(w: &mut BattleWorld) {
    if !w.hits.doom_held_past_drain {
        return;
    }
    let buffs_doom = buffs_doom(w);
    let targets: BTreeSet<EntityRef> =
        w.hits.queued_hits.iter().filter_map(|hit| dooms(w, hit, buffs_doom)).map(|(target, _)| target).collect();
    for target in targets {
        let total = queued_total(w, target);
        w.hits.doom_carry.insert(target, total);
    }
}
