//! Removal from the holder: the rounds `cleanup` runs over the waiting and the live entities, and
//! `remove_at_once` outside a tick.

use crate::pathfinding::grid_entities::EntityRef;

use super::super::battle_entity::BattleEntities;
use super::super::holder_passes::HolderPasses;

pub(super) fn removal_round<W: BattleEntities + HolderPasses>(w: &mut W) -> bool {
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
