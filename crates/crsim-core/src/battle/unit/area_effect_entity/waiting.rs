//! Native-derived: client 17.456 judges a filtered area hit's damage when the pulse lists the target,
//! not when the queued hit drains:
//! a unit waiting to deploy at the pulse takes none even if it deploys before the drain (Rage children
//! gg1/gg2/gg4/182057, Freeze FB171), while buffs still reach it (FB171's flip-tick Bat stays frozen).
//! It is neither pushed nor pulled.

use crate::battle::data::client_17_456;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state::WAITING_TO_DEPLOY;

/// Whether the pulse withholds its damage from `target`; on main the drain's hidden test decides instead.
pub(super) fn damage_withheld(w: &BattleWorld, target: EntityRef) -> bool {
    w.holder.area_damage_judged_at_pulse && w.we(target).view.state == WAITING_TO_DEPLOY
}

/// libg's setState(WAITING_TO_DEPLOY) switches the movement component off, which the pulse's push asks.
pub(super) fn movement_switched_off(w: &BattleWorld, target: EntityRef) -> bool {
    w.we(target).view.state == WAITING_TO_DEPLOY
        && w.records.as_ref().is_some_and(|r| client_17_456::plays(r.tables().version()))
}
