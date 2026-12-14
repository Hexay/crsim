//! What a laser ball's run reads and does through its area effect: the detection, the schedule on
//! a target and the two observer calls. Free fns over the host's handle (an area effect, the only
//! class `ActionOwner.laserBallHost()` answers for).

use super::action_ref::ActionRef;
use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::unit::area_effect_entity::AreaEffectLaserBallHost;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::pathfinding::grid_entities::EntityRef;

/// The host's area effect implementation; panics for any other slot (no other class is a host).
fn area_host(w: &mut BattleWorld, host: EntityRef) -> AreaEffectLaserBallHost<'_> {
    match &w.slots[host.index()] {
        Slot::AreaEffect(_) => AreaEffectLaserBallHost { w, me: host },
        _ => unreachable!("a laser ball host is an area effect"),
    }
}

pub fn detect(w: &mut BattleWorld, host: EntityRef, radius: i32, filter: &GameObjectFilter) -> Vec<i32> {
    area_host(w, host).detect(radius, filter)
}

pub fn schedule(w: &mut BattleWorld, host: EntityRef, target_id: i32, action: ActionRef) {
    area_host(w, host).schedule(target_id, action);
}

pub fn laser_started(w: &mut BattleWorld, host: EntityRef, action: ActionRef, phase: i32, timer_ms: i32) {
    area_host(w, host).laser_started(action, phase, timer_ms);
}

#[allow(clippy::too_many_arguments)]
pub fn laser_fired(
    w: &mut BattleWorld,
    host: EntityRef,
    action: ActionRef,
    count: i32,
    index: i32,
    targets: &[i32],
    scheduled: Option<ActionRef>,
    timer_before: i32,
    timer_after: i32,
) {
    area_host(w, host).laser_fired(action, count, index, targets, scheduled, timer_before, timer_after);
}
