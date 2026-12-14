//! Group and chain, the view, HookStates and the configs.
//! `group()`, `chainNext()` and `inChain()` are the pub fields `group`, `chain_next`, `chained`.
//! split: group/hook_states.rs holds HookStates, group/configs.rs createView and
//! the speed and targeting configs.

mod configs;
mod hook_states;

pub use configs::*;

use crate::battle::action::action_holder::holder_mut;
use crate::battle::action::group_chain::{GroupChain, Member};
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::world_entity;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state as states;
use crate::pathfinding::state::resume_helper;

use super::{CharacterEntity, MOVEMENT_SLOT, TARGETING_SLOT};

impl CharacterEntity {
    pub fn follow(&mut self, projectile: EntityRef) {
        self.unit.as_mut().expect("a character's grid unit state").timers.follow_target = Some(projectile);
    }

    /// libg 0x12a7ff8 (unit +0x1b0 = 0): drops the followed projectile without the removal hooks.
    pub fn unfollow(&mut self) {
        self.unit.as_mut().expect("a character's grid unit state").timers.follow_target = None;
    }

    pub fn deploying(&self) -> bool {
        self.entity.view.state == states::DEPLOYING
    }
}

pub fn link_into_group(w: &mut BattleWorld, me: EntityRef, child: EntityRef) {
    let linked = child;
    w.ch_mut(me).group.insert(0, linked);
    let chain_next = w.ch(me).chain_next;
    let l = w.ch_mut(linked);
    l.group_source = Some(me);
    l.chained = true;
    l.chain_previous = Some(me);
    l.chain_next = chain_next;
    if let Some(next) = chain_next {
        w.ch_mut(next).chain_previous = Some(linked);
    }
    w.ch_mut(me).chain_next = Some(linked);
    let (id, linked_id) = (w.base_id(me), w.base_id(linked));
    w.events.group_linked(w.tick, id, linked_id);
}

/// `&mut` as `actionHolder()` makes each
/// member's holder.
pub fn group_chain(w: &mut BattleWorld, me: EntityRef) -> GroupChain {
    let mut members = Vec::new();
    let chained = w.ch(me).chained;
    if chained {
        let mut head = me;
        while let Some(previous) = w.ch(head).chain_previous {
            head = previous;
        }
        let mut member = Some(head);
        while let Some(m) = member {
            holder_mut(w, m);
            members.push(Member { subject: m, holder: m, is_self: m == me, actions: m });
            member = w.ch(m).chain_next;
        }
    }
    let e = &w.ch(me).entity;
    GroupChain { grouped: chained, members, team: e.side() & 1, row_name: e.data.name.clone() }
}

pub fn link_after(w: &mut BattleWorld, me: EntityRef, previous: Option<EntityRef>) {
    let c = w.ch_mut(me);
    c.chained = true;
    c.chain_previous = previous;
    c.chain_next = None;
    if let Some(previous) = previous {
        w.ch_mut(previous).chain_next = Some(me);
    }
    let id = w.base_id(me);
    let previous_id = previous.map(|p| w.base_id(p));
    w.events.chain_linked(w.tick, id, previous_id);
}

pub fn chain_head(w: &BattleWorld, me: EntityRef) -> Option<EntityRef> {
    if !w.ch(me).chained {
        return None;
    }
    let mut head = me;
    while let Some(previous) = w.ch(head).chain_previous {
        head = previous;
    }
    Some(head)
}

pub fn chain_size(w: &BattleWorld, me: EntityRef) -> i32 {
    let mut head = me;
    while let Some(previous) = w.ch(head).chain_previous {
        head = previous;
    }
    let mut size = 0;
    let mut member = Some(head);
    while let Some(m) = member {
        size += 1;
        member = w.ch(m).chain_next;
    }
    size
}

pub fn link_spawn_into_chain(w: &mut BattleWorld, me: EntityRef, child: EntityRef) {
    let chain_next = w.ch(me).chain_next;
    let c = w.ch_mut(child);
    c.chained = true;
    c.chain_previous = Some(me);
    c.chain_next = chain_next;
    if let Some(next) = chain_next {
        w.ch_mut(next).chain_previous = Some(child);
    }
    w.ch_mut(me).chain_next = Some(child);
    let (child_id, id) = (w.base_id(child), w.base_id(me));
    w.events.chain_linked(w.tick, child_id, Some(id));
}

pub fn released_at_fold(w: &mut BattleWorld, me: EntityRef) {
    world_entity::released_at_fold_base(w, me);
    if leave_chain(w, me) {
        let id = w.base_id(me);
        w.events.chain_unlinked(w.tick, id);
    }
}

pub fn leave_chain(w: &mut BattleWorld, me: EntityRef) -> bool {
    let c = w.ch(me);
    let (previous, next) = (c.chain_previous, c.chain_next);
    if !c.chained && previous.is_none() && next.is_none() {
        return false;
    }
    if let Some(previous) = previous {
        w.ch_mut(previous).chain_next = next;
    }
    if let Some(next) = next {
        w.ch_mut(next).chain_previous = previous;
    }
    let c = w.ch_mut(me);
    c.chain_previous = None;
    c.chain_next = None;
    c.chained = false;
    true
}

/// The group source it left.
pub fn leave_group(w: &mut BattleWorld, me: EntityRef) -> Option<EntityRef> {
    let source = w.ch(me).group_source;
    if let Some(source) = source {
        let group = &mut w.ch_mut(source).group;
        if let Some(at) = group.iter().position(|&m| m == me) {
            group.remove(at);
        }
        w.ch_mut(me).group_source = None;
    }
    source
}

pub fn request_state(w: &mut BattleWorld, me: EntityRef, state: i32) {
    super::set_state(w, me, state);
}

pub fn entity_removed(w: &mut BattleWorld, me: EntityRef, removed: EntityRef) {
    world_entity::entity_removed_base(w, me, removed);
    if w.as_proj(removed).is_some() && super::unit_ref(w, me).timers.follow_target == Some(removed) {
        super::unit_mut(w, me).timers.follow_target = None;
        let (id, removed_id) = (w.base_id(me), w.base_id(removed));
        w.events.follow_left(w.tick, id, removed_id);
        if w.ch(me).entity.view.state != states::CLONE_SETUP {
            let config = super::unit_ref(w, me).state_config.clone();
            let queries = w.ch_mut(me).state_queries();
            super::with_setter(w, me, None, None, |w, setter, host| {
                let mut bound = setter.with_host(host);
                resume_helper::resume(w, me, &config, &queries, &mut Vec::new(), &mut bound);
            });
        }
    }
}

pub fn special_armed(w: &mut BattleWorld, me: EntityRef) {
    let reference = w.ch(me).entity.targeting.reference.expect("an armed special's reference");
    let (view_x, view_y) = {
        let v = &w.ch(me).entity.view;
        (v.x, v.y)
    };
    let r = &w.we(reference).view;
    let (reference_x, reference_y, radius) = (r.x, r.y, r.collision_radius);
    let dx = i64::from(reference_x - view_x);
    let dy = i64::from(reference_y - view_y);
    let view = w.we(reference).target_view.entity;
    let reference_entity = w.entity_of(view);
    let reference_id = w.base_id(reference_entity);
    let c = w.ch(me);
    let data = &c.entity.data;
    let (min, max, load) = (
        radius + data.special_min_range,
        radius + data.special_range,
        data.special_load_time_ms,
    );
    let timer = c.entity.targeting.special_load_timer_ms;
    let id = w.base_id(me);
    w.events.special_armed(w.tick, id, reference_id, dx * dx + dy * dy, min, max, load, timer);
}

pub fn targeting_switched_off(w: &mut BattleWorld, me: EntityRef) {
    if w.ch(me).entity.data.dash_count >= 1 {
        super::dash_reset(w, me);
    }
    w.ch_mut(me).entity.targeting.charge_strike = false;
}

pub fn switch_component(w: &mut BattleWorld, me: EntityRef, slot: i32, on: bool) {
    w.ch_mut(me).entity.base.set_active(slot, on);
    if slot == TARGETING_SLOT && !on {
        targeting_switched_off(w, me);
    }
    let e = &mut w.ch_mut(me).entity;
    if slot == MOVEMENT_SLOT && e.view.movement_component {
        e.view.movement_active = on;
        e.targeting.movement_component_active = on;
    }
}
