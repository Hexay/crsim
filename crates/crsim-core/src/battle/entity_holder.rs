//! The id-sorted live list, the entities waiting to be admitted, and the tick that runs hooks,
//! component passes and action passes over a snapshot. The holder's lists are data; the passes
//! are free functions over the world that owns it (`W: BattleEntities + HolderPasses`).

use std::collections::BTreeMap;

use crate::pathfinding::grid_entities::EntityRef;

use super::battle_entity::{BattleEntities, COMPONENT_SLOTS, IDS_PER_KIND};
use super::entity_actions::{
    PHASE_POST_COMPONENT_TICK, PHASE_POST_GAME_OBJECT_TICK, PHASE_POST_TICK_INIT,
};
use super::holder_passes::HolderPasses;

#[derive(Clone, Debug, Default)]
pub struct EntityHolder {
    live: Vec<EntityRef>,
    pending_additions: Vec<EntityRef>,
    required_ids: BTreeMap<EntityRef, i32>,
    handed_over_by_kind: BTreeMap<i32, i32>,
    ticking: bool,
    in_pending_pass: bool,
    pending_passes_done: bool,
    run_pass_tick: i32,
    /// Client 17.456 does not count down an entity's pending actions on the tick it
    /// spawned.
    pub skip_spawn_tick_countdown: bool,
    /// Client 17.456's MegaMinionHeroAbility launches its return a tick after it is due,
    /// never while stunned (`MegaMinionHeroAbilityRun::return_launches`).
    pub late_return: bool,
    /// Client 17.456 judges filtered area damage at the pulse (`area_effect_entity::waiting`).
    pub area_damage_judged_at_pulse: bool,
    /// Client 17.456 lets a lower-level refresh replace a buff's held level
    /// (`BuffInstance::refresh`).
    pub buff_level_lowers_after_hold: bool,
    /// Client 17.456's damage-taking actions miss a unit dash-immune when its visit began
    /// (`world_entity::take_action_damage`).
    pub action_damage_reads_visit_dash: bool,
    /// Client 17.456's arc pull sets disable_physical in its update only, so the pulled unit
    /// still collides on its start tick (`pull::arc_pull_run::start`).
    pub pull_collides_on_start: bool,
}

impl EntityHolder {
    pub fn new() -> Self {
        EntityHolder { run_pass_tick: -1, ..Default::default() }
    }

    pub fn restore_handed_over(&mut self, kind: i32, count: i32) {
        self.handed_over_by_kind.insert(kind, count);
    }

    pub fn handed_over(&self, kind: i32) -> i32 {
        self.handed_over_by_kind.get(&kind).copied().unwrap_or(0)
    }

    pub fn queued(&self) -> &[EntityRef] {
        &self.pending_additions
    }

    pub fn is_in_pending_pass(&self) -> bool {
        self.in_pending_pass
    }

    pub fn has_pending_pass_ahead(&self) -> bool {
        self.ticking && !self.pending_passes_done
    }

    pub fn run_pass_tick(&self) -> i32 {
        self.run_pass_tick
    }

    pub fn entities(&self) -> &[EntityRef] {
        &self.live
    }

    pub fn require_listed(&mut self, entity: EntityRef, required_id: i32) {
        if !self.pending_additions.contains(&entity) {
            panic!("entity {entity:?} is not waiting to be admitted");
        }
        self.required_ids.insert(entity, required_id);
    }
}

pub fn add(w: &mut impl BattleEntities, entity: EntityRef) {
    let id = w.base(entity).id();
    if id != super::battle_entity::UNASSIGNED_ID {
        panic!("entity {id} is already registered");
    }
    w.add_tag_fold(entity);
    let kind = w.base(entity).kind();
    let counter = w.holder().handed_over(kind);
    w.holder_mut().handed_over_by_kind.insert(kind, counter + 1);
    w.base_mut(entity).assign_id(kind * IDS_PER_KIND + counter % IDS_PER_KIND);
    w.holder_mut().pending_additions.push(entity);
}

pub fn add_registered(w: &mut impl BattleEntities, entity: EntityRef) {
    add(w, entity);
    super::battle_entity::registration_visit(w, entity);
}

/// `addRegistered(entity, requiredId)`.
pub fn add_registered_required(w: &mut impl BattleEntities, entity: EntityRef, required_id: i32) {
    add(w, entity);
    if required_id != 0 {
        w.holder_mut().required_ids.insert(entity, required_id);
    }
    super::battle_entity::registration_visit(w, entity);
}

/// Binary search by id, then identity.
pub fn is_listed(w: &impl BattleEntities, entity: EntityRef) -> bool {
    let id = w.base(entity).id();
    let live = &w.holder().live;
    match live.binary_search_by_key(&id, |e| w.base(*e).id()) {
        Ok(index) => live[index] == entity,
        Err(_) => false,
    }
}

pub fn cleanup<W: BattleEntities + HolderPasses>(w: &mut W) {
    while removal_round(w) {}
    if w.holder().pending_additions.is_empty() {
        return;
    }
    let pending = w.holder().pending_additions.clone();
    let mut admitted = Vec::with_capacity(pending.len());
    for entity in pending {
        let required = w.holder().required_ids.get(&entity).copied();
        if let Some(required) = required
            && !listed_and_not_removable(w, required)
        {
            w.released_at_fold(entity);
            continue;
        }
        w.add_tag_fold(entity);
        admitted.push(entity);
    }
    w.holder_mut().required_ids.clear();
    w.holder_mut().pending_additions.clear();
    let mut live = std::mem::take(&mut w.holder_mut().live);
    live.extend_from_slice(&admitted);
    live.sort_by_key(|e| w.base(*e).id());
    w.holder_mut().live = live;
    if !w.admits_in_arrival_order() {
        admitted.sort_by_key(|e| w.base(*e).id());
    }
    for entity in admitted {
        w.on_registered(entity);
    }
}

fn listed_and_not_removable(w: &mut impl BattleEntities, id: i32) -> bool {
    for i in 0..w.holder().live.len() {
        let entity = w.holder().live[i];
        if w.base(entity).id() == id {
            return !w.is_removable(entity);
        }
    }
    false
}

fn removal_round<W: BattleEntities + HolderPasses>(w: &mut W) -> bool {
    let mut any = false;
    let mut i = 0;
    while i < w.holder().pending_additions.len() {
        let gone = w.holder().pending_additions[i];
        if !w.is_removable(gone) {
            i += 1;
            continue;
        }
        any = true;
        notify_removal(w, gone);
        let holder = w.holder_mut();
        holder.pending_additions.swap_remove(i);
        holder.required_ids.remove(&gone);
        w.actions_released(gone);
    }
    let mut removed = Vec::new();
    drain_removable(w, &mut removed);
    for gone in removed.iter().copied() {
        w.leaving(gone);
        tell_listed(w, gone);
        w.actions_released(gone);
        w.passes_entity_removed(gone);
    }
    any || !removed.is_empty()
}

/// Every waiting then every live entity hears of `gone`, in that order.
fn tell_listed(w: &mut impl BattleEntities, gone: EntityRef) {
    let mut listed = w.holder().pending_additions.clone();
    listed.extend_from_slice(&w.holder().live);
    for entity in listed {
        w.entity_removed(entity, gone);
        let gone_id = w.base(gone).id();
        w.actions_object_left(entity, gone_id);
        w.actions_instigator_left(entity, gone);
        w.parent_removed(entity, gone);
    }
}

pub fn remove_at_once<W: BattleEntities + HolderPasses>(w: &mut W, entity: EntityRef) -> bool {
    if w.holder().ticking {
        panic!("an entity is not removed at once while a tick runs");
    }
    let id = w.base(entity).id();
    let found = w.holder().live.binary_search_by_key(&id, |e| w.base(*e).id());
    let index = match found {
        Ok(index) if w.holder().live[index] == entity => index,
        _ => return false,
    };
    w.leaving(entity);
    w.holder_mut().live.remove(index);
    tell_listed(w, entity);
    w.actions_released(entity);
    w.passes_entity_removed(entity);
    true
}

fn notify_removal<W: BattleEntities + HolderPasses>(w: &mut W, gone: EntityRef) {
    tell_listed(w, gone);
    w.passes_entity_removed(gone);
}

fn pending_pass(w: &mut impl BattleEntities, snapshot: &[EntityRef], phase: i32) {
    w.holder_mut().in_pending_pass = true;
    for &entity in snapshot {
        w.actions_pending_pass(entity, phase);
    }
    w.holder_mut().in_pending_pass = false;
}

fn drain_removable(w: &mut impl BattleEntities, removed: &mut Vec<EntityRef>) {
    let mut i = 0;
    while i < w.holder().live.len() {
        let entity = w.holder().live[i];
        if w.is_removable(entity) {
            w.holder_mut().live.remove(i);
            removed.push(entity);
        } else {
            i += 1;
        }
    }
}

/// Client 17.456: the tick-start entities count down before the closing cleanup, so what that cleanup
/// admits or schedules starts next tick.
fn count_down_before_cleanup<W: BattleEntities + HolderPasses>(w: &mut W, snapshot: &[EntityRef]) {
    for &entity in snapshot {
        w.actions_end_of_tick(entity);
    }
    cleanup(w);
    // Gotcha: `live` is ordered by entity id, not by EntityRef, so search a sorted copy.
    let mut tick_start = snapshot.to_vec();
    tick_start.sort();
    for entity in w.holder().live.clone() {
        if tick_start.binary_search(&entity).is_err() {
            w.spawn_tick_countdown_skipped(entity);
        }
    }
}

pub fn tick<W: BattleEntities + HolderPasses>(w: &mut W, tick: i32) {
    if w.holder().ticking {
        panic!("the entity tick is not re-entrant");
    }
    w.holder_mut().ticking = true;
    w.holder_mut().pending_passes_done = false;
    cleanup(w);
    let snapshot = w.holder().live.clone();
    w.pre_pass(tick, &snapshot);
    for &entity in &snapshot {
        w.pre_hook(entity);
    }
    pending_pass(w, &snapshot, PHASE_POST_TICK_INIT);
    for slot in 0..COMPONENT_SLOTS {
        for &entity in &snapshot {
            if !w.base(entity).has_component(slot) {
                continue;
            }
            w.refresh_component(entity, slot);
            if w.base(entity).is_active(slot) {
                w.visit_component(entity, slot);
            }
        }
    }
    w.holder_mut().run_pass_tick = tick;
    for &entity in &snapshot {
        w.actions_run_pass(entity, tick);
    }
    w.holder_mut().run_pass_tick = -1;
    pending_pass(w, &snapshot, PHASE_POST_COMPONENT_TICK);
    for &entity in &snapshot {
        w.post_hook(entity);
    }
    w.after_post_hooks();
    pending_pass(w, &snapshot, PHASE_POST_GAME_OBJECT_TICK);
    while w.drain_again() {
        pending_pass(w, &snapshot, PHASE_POST_GAME_OBJECT_TICK);
    }
    w.holder_mut().pending_passes_done = true;
    w.post_pass(tick);
    if w.holder().skip_spawn_tick_countdown {
        count_down_before_cleanup(w, &snapshot);
    } else {
        cleanup(w);
        for entity in w.holder().live.clone() {
            w.actions_end_of_tick(entity);
        }
    }
    w.holder_mut().ticking = false;
    w.holder_mut().run_pass_tick = -1;
}
