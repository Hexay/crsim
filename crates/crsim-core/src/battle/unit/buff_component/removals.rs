//! A clone's copy, the removals and the start/remove/stacked
//! hooks. `me` is the carrier (a WorldEntity).

use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::buff_instance::BuffInstance;
use crate::battle::unit::world_entity;
use crate::battle::unit::world_events::values;
use crate::pathfinding::grid_entities::EntityRef;

use super::apply::{built, removed_event};

pub fn copy_from(w: &mut BattleWorld, me: EntityRef, original: EntityRef) {
    for held in &w.we(me).buffs.items {
        if held.buff.on_remove_action.is_some()
            || held.buff.override_charge_range != 0
            || held.buff.spawn_object.is_some()
        {
            crate::refuse!(
                "{} takes a copy of buffs while it carries {}, whose removal is not modelled",
                w.we(me).name(),
                held.buff.name
            );
        }
    }
    let listed = w.we(me).buffs.items.clone();
    for mut held in listed {
        let items = &mut w.we_mut(me).buffs.items;
        if let Some(at) = items.iter().position(|i| i.key == held.key) {
            items.remove(at);
        }
        on_removed(w, me, &mut held);
    }
    let originals = w.we(original).buffs.items.clone();
    for instance in originals {
        let key = w.next_buff_key();
        let copy = instance.copy(key);
        w.we_mut(me).buffs.items.push(copy.clone());
        on_listed(w, me, &copy);
        let value = values::buff_instance(w, &copy);
        let (tick, original_id, id) = (w.tick, w.base_id(original), w.base_id(me));
        w.events.buff_copied(tick, original_id, id, value);
    }
    let mut i = 0;
    while i < w.we(me).buffs.items.len() {
        let instance = &w.we(me).buffs.items[i];
        if instance.buff.not_cloned {
            let (name, parent) = (instance.buff.name.clone(), instance.parent);
            remove_parented(w, me, &name, parent);
        }
        i += 1;
    }
}

pub fn remove_row(w: &mut BattleWorld, me: EntityRef, buff: &str) {
    remove_matching(w, me, buff, None);
}

pub fn remove_parented(w: &mut BattleWorld, me: EntityRef, buff: &str, parent: Option<EntityRef>) {
    remove_matching(w, me, buff, parent);
}

/// The shared body of removeRow (parent null) and removeParented.
fn remove_matching(w: &mut BattleWorld, me: EntityRef, buff: &str, parent: Option<EntityRef>) {
    let mut i = w.we(me).buffs.items.len();
    while i > 0 {
        i -= 1;
        let instance = &w.we(me).buffs.items[i];
        if instance.buff.name == buff && instance.parent == parent {
            let mut instance = w.we_mut(me).buffs.items.remove(i);
            on_removed(w, me, &mut instance);
            removed_event(w, me, &instance);
        }
    }
}

pub fn delete_death_spawns(w: &mut BattleWorld, me: EntityRef) {
    let mut i = w.we(me).buffs.items.len();
    while i > 0 {
        i -= 1;
        let buff = w.we(me).buffs.items[i].buff.clone();
        if buff.death_spawn_count < 1 {
            continue;
        }
        if buff.invisible || buff.lock_target || buff.override_charge_range != 0 {
            crate::refuse!(
                "{} deletes {} at the end of a Kamikaze hit, a death spawn buff that is invisible, locks the target or gives a charge range, which is not modelled",
                w.we(me).name(),
                buff.name
            );
        }
        let instance = w.we_mut(me).buffs.items.remove(i);
        removed_event(w, me, &instance);
    }
}

pub fn remove_on_attack(w: &mut BattleWorld, me: EntityRef) {
    let mut i = w.we(me).buffs.items.len();
    while i > 0 {
        i -= 1;
        if i >= w.we(me).buffs.items.len() {
            crate::refuse!(
                "{} removes buffs on attack past the end of its shortened list, not modelled",
                w.we(me).name()
            );
        }
        let buff = w.we(me).buffs.items[i].buff.clone();
        if buff.remove_on_attack {
            remove_row(w, me, &buff.name);
        }
    }
}

pub fn on_listed(w: &mut BattleWorld, me: EntityRef, instance: &BuffInstance) {
    let entity = w.we_mut(me);
    if instance.buff.invisible {
        entity.buffs.invisible_count += 1;
    }
    if instance.buff.lock_target {
        entity.targeting.target_locking_buffs += 1;
    }
}

pub fn on_removed(w: &mut BattleWorld, me: EntityRef, instance: &mut BuffInstance) {
    if instance.buff.override_charge_range != 0 {
        crate::refuse!(
            "{} loses {}, which gives a charge range, not modelled",
            w.we(me).name(),
            instance.buff.name
        );
    }
    let buff = instance.buff.clone();
    crate::trace!(w, "BuffComp_removeAt", w.base_id(me), &buff.name, instance.remaining);
    hook(w, me, instance, buff.on_remove_action.as_deref(), false);
    let entity = w.we_mut(me);
    if buff.invisible {
        entity.buffs.invisible_count -= 1;
    }
    if buff.lock_target {
        entity.targeting.target_locking_buffs -= 1;
    }
    instance.forget_parent();
}

/// `instance` is the instance as it stands at the call (a listed one's current copy).
pub fn hook(
    w: &mut BattleWorld,
    me: EntityRef,
    instance: &BuffInstance,
    action: Option<&str>,
    start: bool,
) {
    let Some(action) = action else {
        return;
    };
    let row = match w.we(me).buffs.hook_rows.get(action) {
        Some(&row) => row,
        None => {
            let actions = w.actions.clone().expect("the world's action rows are loaded");
            let tree = built(actions.build(action, &w.binding(me)));
            let row = w.adopt(tree);
            w.we_mut(me).buffs.hook_rows.insert(action.to_owned(), row);
            row
        }
    };
    let value = values::buff_instance(w, instance);
    let (tick, id) = (w.tick, w.base_id(me));
    w.events.buff_hook_scheduled(tick, id, value, action, start);
    let holder = world_entity::action_holder(w, me);
    action_holder::schedule_caused(w, holder, row, OWN_DELAY, false, Some(holder));
}
