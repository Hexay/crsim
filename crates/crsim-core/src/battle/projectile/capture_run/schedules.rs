//! The capture run's schedules on its owner and a capture, and the nearest object.

use super::CaptureRun;
use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::projectile::capture_host;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::world_entity;
use crate::pathfinding::grid_entities::EntityRef;

pub fn schedule_on_owner(
    w: &mut BattleWorld,
    run: &mut CaptureRun,
    cause: EntityRef,
    action: &str,
) {
    let (tick, owner, cause_id) = (w.tick(), capture_host::owner(w, run.host), w.base_id(cause));
    let owner = w.base_id(owner);
    w.events.capture_scheduled(tick, owner, cause_id, action);
    capture_host::schedule_on_owner(w, run.host, cause, action);
}

pub fn schedule_on_unit(w: &mut BattleWorld, run: &mut CaptureRun, unit: EntityRef, action: &str) {
    let (tick, unit_id, owner) = (w.tick(), w.base_id(unit), capture_host::owner(w, run.host));
    let owner = w.base_id(owner);
    w.events.capture_scheduled(tick, unit_id, owner, action);
    action_holder::holder_mut(w, unit);
    let built = world_entity::build_action(w, unit, action);
    let instigator = capture_host::action_holder(w, run.host);
    action_holder::schedule_caused(w, unit, built, OWN_DELAY, false, Some(instigator));
}

pub fn nearest(w: &BattleWorld, objects: &[EntityRef], x: i32, y: i32) -> Option<EntityRef> {
    let mut best = i32::MAX;
    let mut pick = None;
    for object in objects {
        let view = &w.we(*object).view;
        let dx = x - view.x;
        let dy = y - view.y;
        let squared = dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy));
        if squared < best {
            best = squared;
            pick = Some(*object);
        }
    }
    pick
}
