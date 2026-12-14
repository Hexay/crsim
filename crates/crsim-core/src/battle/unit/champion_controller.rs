//! One champion slot of a king: the champion it follows, its cooldown, charges and button state.
//! An ActionInstance's run: it is `Run::ChampionController` in the king's action holder.
//! Split: champion_controller/step.rs holds follow, compute, the step and the payment,
//! champion_controller/play.rs assignment and card plays, champion_controller/event.rs
//! the slot's rendering as an event argument.

mod event;
mod play;
mod step;

pub use event::*;
pub use play::*;
pub use step::*;

use std::sync::Arc;

use crate::battle::action::action_ref::ActionRef;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::unit_data::UnitData;
use crate::pathfinding::grid_entities::EntityRef;

pub const UNKNOWN: i32 = 0;
pub const ABSENT: i32 = 1;
pub const READY: i32 = 2;
pub const DEPLOYING: i32 = 3;
pub const LIMITED_AVAILABILITY: i32 = 4;
pub const ALL_CHARGES_CONSUMED: i32 = 6;
pub const PENDING: i32 = 7;
pub const ON_COOLDOWN: i32 = 8;
pub const NOT_ENOUGH_ELIXIR: i32 = 9;
pub const CASTING: i32 = 10;
pub const DISABLED: i32 = 11;
pub const TEMPORARILY_UNAVAILABLE: i32 = 12;
pub const NO_YET_AVAILABLE: i32 = 13;
const STATE_NAMES: [&str; 15] = [
    "ChampionUnknown",
    "ChampionAbsent",
    "Ready",
    "ChampionDeploying",
    "LimitedAvailability",
    "ERR_START",
    "AllChargesConsumed",
    "ChampionPending",
    "OnCooldown",
    "NotEnoughElixir",
    "ChampionCasting",
    "Disabled",
    "TemporarilyUnavailable",
    "NoYetAvailable",
    "ERR_MAX",
];
const STEP_MS: i32 = 50;
pub const UNLIMITED: i32 = -1;
const INITIAL_COOLDOWN_MS: i32 = 1000;
const SHARED_CHAMPION_COOLDOWNS: bool = false;

/// Gotcha: the fns taking `ctl` beside `w` need the run taken out of the king's holder first; a
/// read of a king's slot from inside them answers this slot from `ctl` (`slot_champion`).
#[derive(Clone, Debug)]
pub struct ChampionController {
    pub king: EntityRef,
    /// The ChampionAbility action the run was started for.
    pub row: ActionRef,
    pub slot: i32,
    pub champion: Option<Arc<UnitData>>,
    pub deploy_index: i32,
    pub cooldown_ms: i32,
    pub cooldown_full_ms: i32,
    pub charges: i32,
    pub state: i32,
    pub r#override: i32,
    pub trigger_ms: i32,
    pub paid_mana: i32,
    pub deck_index: i32,
    pub champions: Vec<EntityRef>,
}

impl ChampionController {
    /// The run's own state; its ActionInstance is built from `row` by the action module.
    pub fn new(king: EntityRef, row: ActionRef, slot: i32) -> Self {
        ChampionController {
            king,
            row,
            slot,
            champion: None,
            deploy_index: -1,
            cooldown_ms: 0,
            cooldown_full_ms: INITIAL_COOLDOWN_MS,
            charges: UNLIMITED,
            state: ABSENT,
            r#override: 0,
            trigger_ms: 0,
            paid_mana: 0,
            deck_index: -1,
            champions: Vec::new(),
        }
    }

    pub fn set_override(&mut self, written: i32) {
        self.r#override = written;
    }

    pub fn force_cooldown(&mut self) {
        self.cooldown_ms = self.cooldown_full_ms;
    }

    pub fn refill_charges(&mut self) {
        self.charges = champion_ability_of(&self.champion).max_charges;
    }

    pub fn follow_spawned(&mut self, index: i32) {
        self.follow(index);
    }

    pub fn set_deck_index(&mut self, index: i32) {
        self.deck_index = index;
    }

    fn follow(&mut self, index: i32) {
        self.deploy_index = index;
        if !SHARED_CHAMPION_COOLDOWNS {
            self.cooldown_ms = 0;
        }
        let max_charges = champion_ability_of(&self.champion).max_charges;
        self.charges = if max_charges > 0 { max_charges } else { UNLIMITED };
        self.state = DEPLOYING;
    }
}

/// `champion.ability()`, read without a check: a row without one panics.
fn champion_ability_of(champion: &Option<Arc<UnitData>>) -> &crate::battle::unit::ability_data::AbilityData {
    champion
        .as_ref()
        .expect("a followed champion")
        .ability
        .as_ref()
        .expect("a champion row with an ability")
}

pub fn state_named(name: &str) -> i32 {
    let index = STATE_NAMES.iter().position(|n| *n == name).map_or(-1, |i| i as i32);
    index.max(UNKNOWN)
}

pub fn champions(ctl: &ChampionController) -> Vec<EntityRef> {
    ctl.champions.clone()
}

pub fn side(w: &BattleWorld, ctl: &ChampionController) -> i32 {
    w.tower(ctl.king).side()
}

pub fn follows(w: &BattleWorld, ctl: &ChampionController, unit: EntityRef) -> bool {
    let c = w.ch(unit);
    let ability = c.entity.data.ability.as_ref();
    let Some(champion) = &ctl.champion else {
        return false;
    };
    c.entity.side() == side(w, ctl)
        && c.deploy_index == ctl.deploy_index
        && !c.clone
        && ability.is_some()
        && champion.ability.is_some()
        && ability.map(|a| &a.name) == champion.ability.as_ref().map(|a| &a.name)
}

pub fn allows_reassignment(w: &BattleWorld, ctl: &ChampionController) -> bool {
    allow_dynamic_reassignments(w, ctl)
}

/// `row.isAllowDynamicReassignments()` of the slot's ChampionAbility row.
fn allow_dynamic_reassignments(w: &BattleWorld, ctl: &ChampionController) -> bool {
    use crate::battle::action::battle_action::Action;
    match w.tree(ctl.row.tree).get(ctl.row.id) {
        Action::ChampionAbility(a) => a.allow_dynamic_reassignments,
        _ => panic!("a champion slot's row is a ChampionAbility"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The stateNamed assertions of ActionRowsTest's ability-button test.
    #[test]
    fn state_named_matches_exact_names_only() {
        assert_eq!(state_named("ChampionPending"), PENDING);
        assert_eq!(state_named("championpending"), 0);
    }
}
