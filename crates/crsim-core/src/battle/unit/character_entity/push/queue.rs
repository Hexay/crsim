//! The held reference, the target queue and the height
//! samples.

use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_entity::TARGETING_SLOT;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::r#move::movement_state::MovementState;

pub fn reference_held(w: &BattleWorld, me: EntityRef) -> bool {
    let e = &w.ch(me).entity;
    e.base.is_active(TARGETING_SLOT) && e.targeting.reference.is_some()
}

pub fn current_target(w: &BattleWorld, me: EntityRef) -> Option<EntityRef> {
    let e = &w.ch(me).entity;
    if !e.base.is_active(TARGETING_SLOT) {
        return None;
    }
    let reference = e.targeting.reference?;
    w.known.get(&reference).copied()
}

pub fn mark_target(w: &mut BattleWorld, me: EntityRef, target: EntityRef, priority: i32) {
    let current = current_target(w, me).map(|c| w.base_id(c));
    let (id, target_id) = (w.base_id(me), w.base_id(target));
    w.events.uppercut_marked(w.tick, id, target_id, priority, current);
    let queue = &mut w.ch_mut(me).target_queue;
    for entry in queue.iter_mut() {
        if entry[0] == target_id {
            entry[1] = entry[1].max(priority);
            return;
        }
    }
    queue.push([target_id, priority]);
}

pub fn height_samples(w: &BattleWorld, me: EntityRef) -> Option<&MovementState> {
    let c = w.ch(me);
    match &c.unit {
        Some(unit) if c.entity.has_movement_component() => Some(&unit.movement),
        _ => None,
    }
}

/// For foldLayer, which clears the samples it folds.
pub fn height_samples_mut(w: &mut BattleWorld, me: EntityRef) -> Option<&mut MovementState> {
    let c = w.ch_mut(me);
    let has_movement = c.entity.has_movement_component();
    match &mut c.unit {
        Some(unit) if has_movement => Some(&mut unit.movement),
        _ => None,
    }
}
