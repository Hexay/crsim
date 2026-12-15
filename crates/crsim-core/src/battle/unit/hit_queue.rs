//! The world's queue of hits: what systems deal during the tick, held for the drain that deals it
//! in order. A world-level component (`BattleWorld.hits`); fns that reach the world are free fns.
//! Split: hit_queue/queued.rs holds the queued records and queuedKill, direct.rs the direct hits,
//! reflect.rs the reflect, kills.rs kills and area hits, projectile.rs projectile hits and the
//! travelling hit, typed.rs the typed queues, drain.rs the drain (area effect hits in area_hits.rs),
//! buffs.rs capture, buff and area effect hits.

mod area_hits;
mod buffs;
mod direct;
mod doom;
mod drain;
mod kills;
mod late;
mod projectile;
mod queued;
mod reflect;
mod travelling;
mod typed;

use std::collections::{BTreeMap, HashMap};

use rustc_hash::FxBuildHasher;

use crate::battle::action::action_ref::{ActionRef, TreeId};
use crate::battle::action::battle_action::ActionId;
use crate::battle::action::damage_type::DamageType;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

pub use area_hits::*;
pub use buffs::*;
pub use direct::*;
pub use doom::*;
pub use drain::*;
pub use kills::*;
pub use late::*;
pub use projectile::*;
pub use queued::*;
pub use reflect::*;
pub use travelling::*;
pub use typed::*;

/// The hit speed scale a reflect's buff time is read against.
pub const REFLECT_SCALE_BASE: i32 = 100;

#[derive(Clone, Debug, Default)]
pub struct HitQueue {
    pub queued_hits: Vec<QueuedHit>,
    /// Keyed by entity identity; lookup only, so a hash map, cleared each drain with its capacity kept.
    pub queued_total_starts: HashMap<EntityRef, i32, FxBuildHasher>,
    /// True while a reflect runs; a reflect inside it refuses. Reset even when the reflect refuses.
    pub reflecting: bool,
    /// The tick of the last drain (`drain_typed_hits`).
    pub drained_tick: Option<i32>,
    /// Client 17.456 applies an action kill queued after the tick's drain on
    /// that tick; crsim refuses it (`kill`).
    pub refuse_kill_after_drain: bool,
    /// Client 17.456: the queue drains again after the post-game-object pending pass,
    /// and an action heal is queued (`late.rs`).
    pub late_drain: bool,
    /// The tick of the last late drain.
    pub late_drained_tick: Option<i32>,
    /// Recorder for tests: what the late drain dealt, as "kind row".
    pub late_reach: Option<std::collections::BTreeSet<String>>,
    /// Client 17.456: queued damage skips the queue-side DamageReduction
    /// (`buff_component::unprotected_reduction`).
    pub reduces_once_at_entry: bool,
    /// Client 17.456: a Kamikaze's kill deletes its death-spawn buffs again
    /// (`kills::kamikaze_kill_now`).
    pub kamikaze_kill_deletes_death_spawns: bool,
    /// Client 17.456: a reflect's once-per-attack key is a rider's own attack, not its
    /// parent's (`reflect::reflect_hit`).
    pub reflect_keys_rider: bool,
    /// Client 17.456: a buff's damage tick is also dropped at the buff's visit when its
    /// target is dodging damage, or hidden unless the buff is DamagesHidden (`buff_component::visit::over_time`).
    pub buff_hit_dodged_at_visit: bool,
    /// Client 17.456: a DamagesHidden buff tick passes the tunnelling test at its deal
    /// (`DamageHost::untouchable`).
    pub hidden_buff_reaches_tunnelling: bool,
    /// Client 17.456: a drain deals its queued ActionHeals before the hits queued
    /// beside them (`drain::drain_typed_hits`).
    pub heals_drain_first: bool,
    /// Client 17.456: a buff's heal tick is queued at its visit and dealt at the drain, so the run
    /// pass and pending-damage tests before it see the unhealed hit points (libg BuffInstance_update
    /// 0x12ac924 -> 0x1303298 heal list, dealt first by HitQueue_drain 0x1303558; crafts LT1, LN1).
    pub buff_heals_queued: bool,
    /// Client 17.456: an action's or an area effect's hit is not queued for a target immune when it is
    /// queued (`typed::immune_at_push`).
    pub damage_gated_at_push: bool,
    /// Client 17.456: queued damage is reduced by its target's DamageReduction as it stood
    /// when the damage was queued (an area pulse, a buff's tick at its visit), not at the drain
    /// (`typed::pulse_reduction`).
    pub reduction_at_queue: bool,
    /// The target whose entry DamageReduction is fixed to this percent while a queued hit
    /// deals (`area_hits.rs`, `buffs::deal_buff_damage_now`).
    pub entry_reduction_fixed: Option<(EntityRef, i32)>,
    /// Client 17.456: the evolved Dart Goblin's poison ticks kill for no side, so no killed
    /// action or death elixir follows (`blowdart_damage_run.rs`).
    pub blowdart_poison_sideless: bool,
    /// Client 17.456: a damage-taking action's hit from a source whose buffs scale its
    /// damage takes those percents once, at the deal (`drain::drain_action_damage`, craft RR2).
    pub action_hit_percents_at_deal: bool,
    /// Client 17.456: a countered direct hit lands no BuffOnDamage (craft RR2); 16.635
    /// refuses it (`ghost_hosts::counter_target`).
    pub countered_hit_drops_buff: bool,
    /// The attacker whose direct hit a counter took during the current drain entry.
    pub countered: Option<EntityRef>,
    /// Client 17.456: a drained hit that never reaches HitpointComp_applyHit 0x12fd494 stays in its target's doom
    /// total until the target's hp visit 0x12fbc58 (`doom::doom_carry_at_drain`).
    pub doom_held_past_drain: bool,
    /// The doom total each entity kept through the last drain (`doom_held_past_drain`).
    pub doom_carry: BTreeMap<EntityRef, i32>,
}

/// The entity a view names: None for an entity that has left the battle.
/// Gotcha: `BattleWorld::entity_of` returns a bare EntityRef, which cannot say null.
pub(crate) fn entity_of(w: &BattleWorld, view: EntityRef) -> Option<EntityRef> {
    w.known.get(&view).copied()
}

/// A damage type's action as an ActionRef in the tree its typed hit was queued with.
pub(crate) fn type_action(tree: Option<TreeId>, kind: &DamageType, action: ActionId) -> ActionRef {
    match tree {
        Some(tree) => ActionRef::new(tree, action),
        // Every typed queue passes the tree a type with actions was adopted in (hit_queue/typed.rs).
        None => crate::refuse!(
            "crsim: the damage type {}'s action was queued without its adopted tree, not supported",
            kind.name
        ),
    }
}

/// The view's flags hold the no-damage bit.
pub(crate) fn takes_no_damage(w: &BattleWorld, entity: EntityRef) -> bool {
    let view = &w.we(entity).view;
    (view.flags & view.flag_bits.no_damage()) != 0
}
