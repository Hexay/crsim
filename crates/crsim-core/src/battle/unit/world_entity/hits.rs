//! Held projectiles, the hit queries, hit listeners and the burst host. Split: hit_host.rs holds
//! the hit queries, charge.rs the charge hooks.

#[path = "hit_host.rs"]
mod hit_host;

pub use hit_host::*;

use crate::battle::action::action_holder;
use crate::battle::action::action_instance::{self, ActionInstance};
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_run::Run;
use crate::battle::action::battle_action::defaults;
use crate::battle::action::musketeer_snipe::MusketeerSnipe;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::battle::unit::buff_component;
use crate::battle::unit::character_entity;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::target::hit_application;
use crate::pathfinding::target::removal_notice;
use crate::pathfinding::target::targeting_state::TargetingState;

use crate::battle::unit::combat_gate::WorldViews;

use super::charge::{listed_holder, with_targeting};
use super::set_attack_sequence_index;

pub fn hold(w: &mut BattleWorld, me: EntityRef, projectile: EntityRef) {
    let e = w.we_mut(me);
    e.targeting.visit_suspended = true;
    e.held = Some(projectile);
}

pub fn entity_removed(w: &mut BattleWorld, me: EntityRef, removed: EntityRef) {
    match w.slot(me) {
        Slot::Character(_) => character_entity::entity_removed(w, me, removed),
        _ => entity_removed_base(w, me, removed),
    }
}

pub fn entity_removed_base(w: &mut BattleWorld, me: EntityRef, removed: EntityRef) {
    if w.as_we(removed).is_some() {
        let replacement = w.as_ch(removed).and_then(|c| c.morphed_into);
        with_targeting(w, me, |w, t| {
            removal_notice::entity_removed(t, removed, replacement, &WorldViews::new(w));
        });
    }
    if w.we(me).held == Some(removed) {
        let e = w.we_mut(me);
        e.held = None;
        e.targeting.visit_suspended = false;
        let (unit, projectile) = (w.base_id(me), w.base_id(removed));
        w.events.hold_left(w.tick, unit, projectile);
    }
    buff_component::entity_removed(w, me, removed);
}

/// The hit listeners' chain from the last listed down, each run taken out for its call. A run
/// removed by an earlier one's call is skipped (each is called on the snapshot).
fn listened(w: &mut BattleWorld, me: EntityRef, damage: i32, hit_id: i32, crown_tower: bool) -> i32 {
    let runs = hit_listener_runs(w, me);
    let mut out = damage;
    for &serial in runs.iter().rev() {
        let Some(mut run) = action_instance::take_run(w, me, serial) else {
            continue;
        };
        if let Run::GiantBufferBuffRun(r) = &mut run {
            let action = action_instance::action(w, me, serial);
            out = r.damage(w, action, out, hit_id, crown_tower);
        }
        action_instance::put_run(w, me, serial, run);
    }
    out
}

pub fn projectile_registered(w: &mut BattleWorld, me: EntityRef, projectile: EntityRef) {
    let runs = hit_listener_runs(w, me);
    for &serial in runs.iter().rev() {
        let Some(run) = action_instance::take_run(w, me, serial) else {
            continue;
        };
        let action = action_instance::action(w, me, serial);
        let copy = match &run {
            Run::GiantBufferBuffRun(r) => r.projectile_copy(w, action, projectile),
            _ => None,
        };
        action_instance::put_run(w, me, serial, run);
        if let Some(copy) = copy {
            list_copy(w, projectile, action, Run::GiantBufferBuffRun(Box::new(copy)));
        }
    }
}

/// `holder.list(copy)`: the copy carries its row's tags.
fn list_copy(w: &mut BattleWorld, holder: EntityRef, action: ActionRef, run: Run) {
    let instance = ActionInstance::new(w, action, run);
    let tags = defaults::tags(&w.tree(action.tree), action.id);
    action_holder::holder_mut(w, holder).list(instance, tags);
}

pub fn listened_damage(w: &mut BattleWorld, me: EntityRef, damage: i32, hit_id: i32) -> i32 {
    listened(w, me, damage, hit_id, false)
}

/// Whether a listed run matches; none for a king tower or an entity without a holder. Gotcha:
/// a run taken out for its own hook is `Run::None` and matches nothing.
fn any_run(w: &BattleWorld, me: EntityRef, test: impl Fn(&Run) -> bool) -> bool {
    listed_holder(w, me).is_some_and(|h| h.running.iter().any(|i| test(&i.run)))
}

/// The serials of the GiantBufferBuff runs.
fn hit_listener_runs(w: &BattleWorld, me: EntityRef) -> Vec<u32> {
    let Some(holder) = listed_holder(w, me) else {
        return Vec::new();
    };
    holder
        .running
        .iter()
        .filter(|i| matches!(i.run, Run::GiantBufferBuffRun(_)))
        .map(|i| i.serial)
        .collect()
}

fn ghost_evo_running(w: &BattleWorld, me: EntityRef) -> bool {
    any_run(w, me, |r| matches!(r, Run::GhostEvoRun(_)))
}

fn snipe_running(w: &BattleWorld, me: EntityRef) -> bool {
    any_run(w, me, |r| matches!(r, Run::MusketeerSnipeRun(_)))
}

pub fn reference_stored(w: &mut BattleWorld, me: EntityRef, reference: Option<EntityRef>) {
    if w.we(me).action_holder.is_some() {
        let id = reference.map_or(MusketeerSnipe::NONE, |r| w.we(r).view.id);
        action_holder::reference_stored(w, me, id);
    }
    super::run_target_change_action(w, me, reference);
}

fn burst_attack_running(w: &BattleWorld, me: EntityRef) -> bool {
    any_run(w, me, |r| matches!(r, Run::BurstAttackRun(_)))
}

/// The host is the entity itself.
pub fn burst_attack_host(_w: &mut BattleWorld, me: EntityRef, _action: ActionRef) -> EntityRef {
    me
}

pub fn burst_attack_targeting_active(w: &BattleWorld, me: EntityRef) -> bool {
    w.we(me).base.is_active(0)
}

pub fn burst_attack_attack_timer_ms(w: &BattleWorld, me: EntityRef) -> i32 {
    w.we(me).targeting.attack_timer_ms
}

pub fn burst_attack_time_step(w: &BattleWorld, me: EntityRef, step_ms: i32) -> i32 {
    w.we(me).buffs.hit_speed(step_ms)
}

pub fn burst_attack_set_attack_sequence_index(w: &mut BattleWorld, me: EntityRef, index: i32) {
    set_attack_sequence_index(w, me, index, false);
}

/// `t` is the entity's targeting, held out of its slot by the visit.
pub fn hit_sink(
    w: &mut BattleWorld,
    me: EntityRef,
    t: &mut TargetingState,
    target: Option<EntityRef>,
    sequence_index: i32,
    last: bool,
) -> bool {
    super::refuse_hit(w, me);
    // Gotcha: HitHost's getters read the slot's targeting, which the visit holds out, and battle
    // code (a pingpong launch, a typed hit) writes it; the slot holds a copy of `t` for the hit and
    // its writes go back into `t`.
    let before = t.clone();
    let saved = std::mem::replace(&mut w.we_mut(me).targeting, t.clone());
    let r = hit_application::apply_with_last(t, target, sequence_index, last, &mut HitHost { w, me });
    let written = std::mem::replace(&mut w.we_mut(me).targeting, saved);
    t.merge_writes(&before, &written);
    r
}
