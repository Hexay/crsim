//! 17.456 RESOLVER_STRATEGY_CURRENT_TARGET (strategy 0 in libg's parser 0x111a528). As the first strategy,
//! resolveOne (0x1119228) answers the owner's target reference (GameObject_getTargetReference 0x12ba45c)
//! before any shape, filter or ignore list, and resolveMany (0x1119da4) answers nothing.

use crate::battle::action::action_owner::name_of;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::set_indicator_on_target::Candidate;
use crate::battle::data::client_17_456;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::battle::unit::character_entity;
use crate::pathfinding::grid_entities::EntityRef;

pub const CURRENT_TARGET: &str = "RESOLVER_STRATEGY_CURRENT_TARGET";

pub fn leads(w: &BattleWorld, strategies: &[String]) -> bool {
    strategies.first().is_some_and(|s| s == CURRENT_TARGET)
        && w.records.as_ref().is_some_and(|r| client_17_456::plays(r.tables().version()))
}

pub fn resolve(w: &BattleWorld, owner: EntityRef, me: ActionRef, amount: i32, action: &str) -> Vec<Candidate> {
    if amount != 1 {
        return Vec::new();
    }
    // Only Character_setLevel 0x12a46c8 adds components; a projectile or area effect has no comp[0].
    let target = match w.slot(owner) {
        Slot::Character(_) => character_entity::current_target(w, owner),
        Slot::Projectile(_) | Slot::AreaEffect(_) => None,
        Slot::Tower(_) | Slot::ActionOwner(_) => crate::refuse!(
            "{action} resolves the current target of a tower or an action owner, which is not modelled"
        ),
    };
    target.map(|t| Candidate::new(t, name_of(w, me))).into_iter().collect()
}
