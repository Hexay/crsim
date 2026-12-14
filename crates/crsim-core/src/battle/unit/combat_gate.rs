//! Whether an entity's targeting runs this tick, and the drop of a reference it may not keep.
//! Split: combat_gate/views.rs holds the world as the visits' arena.

mod views;

#[cfg(test)]
mod tests;

pub use views::WorldViews;

use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::world_entity;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state as states;
use crate::pathfinding::target::targeting_outcome::TargetingOutcome;
use crate::pathfinding::target::targeting_visit;

pub const HIT_SPEED_STEP_MS: i32 = 50;

/// `me` owns the view and the targeting (`w.we(me)`); `resume` is `world_entity::resume_after_drop`.
#[allow(clippy::too_many_arguments)]
pub fn targeting_on(
    w: &mut BattleWorld,
    me: EntityRef,
    targeting_on: bool,
    alive: bool,
    hit_speed: i32,
    row_has_hit_points: bool,
    keep_current_target: bool,
    route_preparer: &mut dyn FnMut(&mut BattleWorld),
) -> bool {
    let view = &w.we(me).view;
    let state = view.state;
    if (view.flags & view.flag_bits.keeps_targeting_off()) != 0 {
        return false;
    }
    if state == states::WAITING_TO_DEPLOY {
        return false;
    }
    if state == states::CASTING && keep_current_target {
        return false;
    }
    if alive && view.deploy_countdown <= 0 && hit_speed != 0 {
        if state == states::ABILITY_FOLLOW_UP {
            return false;
        }
        if state != states::FOLLOWING_REMOVED && state != states::CLONE_SETUP {
            return true;
        }
    }
    // Native-derived: Touchdown's gate store is a forced refresh (libg 0x12a59f0 passes
    // isTouchdown), so a stun clears a reference-less attack too (native 052342's Monk; craft TI).
    let touchdown = w.touchdown_mode();
    if state != states::CLONE_SETUP
        && (targeting_on || hit_speed == 0)
        && (touchdown || w.we(me).targeting.reference.is_some())
    {
        let mut outcome = TargetingOutcome { route_preparer: true, ..TargetingOutcome::default() };
        // Gotcha: the setter works on a copy, so a listener reading the entity sees the old state;
        // what a listener writes to the slot (MusketeerSnipe's index reset) is merged back.
        let mut targeting = w.we(me).targeting.clone();
        let before = targeting.clone();
        let mut views = WorldViews { w: &mut *w, route_preparer: Some(route_preparer) };
        targeting_visit::store_no_reference(&mut targeting, &mut views, &mut outcome, touchdown);
        let written = std::mem::replace(&mut w.we_mut(me).targeting, targeting);
        w.we_mut(me).targeting.merge_writes(&before, &written);
        if outcome.resume_requested {
            world_entity::resume_after_drop(w, me);
        }
    }
    !row_has_hit_points && targeting_on
}
