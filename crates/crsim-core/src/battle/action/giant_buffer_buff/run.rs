//! GiantBufferBuff's run: the end after the giver leaves, the damage hook on the completing hit,
//! the count and its action, and the copies its owner's projectiles carry.

use std::collections::BTreeSet;

use super::{columns_of, FINISHING, RUNNING};
use crate::battle::action::action_holder::{self as ah, OWN_DELAY};
use crate::battle::action::action_instance as ai;
use crate::battle::action::action_owner as ao;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::combat::level_scaling;
use crate::pathfinding::combat::rarity_table::RarityTable;
use crate::pathfinding::combat::scaling_globals::ScalingGlobals;
use crate::pathfinding::combat::scaling_mode::ScalingMode;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::math::fixed_math;

const NO_MULTIPLIER: i32 = 1000;
const BERSERKER: &str = "Berserker";
const BERSERKER_INDEX: i32 = 2;
const STEP_MS: i32 = 50;

/// The GiantBufferBuff run; it reads the action's columns through its instance's action. `hits` is only added to and cleared.
#[derive(Clone, Debug, Default)]
pub struct GiantBufferBuffRun {
    pub owner: EntityRef,
    pub on_projectile: bool,
    pub phase: i32,
    pub source: i32,
    pub rarity: Option<RarityTable>,
    pub packed_level: i32,
    pub counter: i32,
    pub countdown_ms: i32,
    pub hits: BTreeSet<i32>,
}

impl GiantBufferBuffRun {
    pub fn new(owner: EntityRef) -> Self {
        GiantBufferBuffRun { owner, ..Default::default() }
    }

    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        self.hits.clear();
        if self.on_projectile {
            return;
        }
        let action = ai::action(w, holder, serial);
        let finish_ms = columns_of(w, action).finish_if_instigator_dies_ms;
        if self.phase == RUNNING {
            if self.source == 0 || finish_ms < 0 {
                return;
            }
            if ao::live_object(w, self.owner, self.source) {
                return;
            }
            self.phase = FINISHING;
            self.countdown_ms = finish_ms - STEP_MS;
            if self.countdown_ms <= 0 {
                self.end(w, holder, serial);
            }
        } else if self.phase == FINISHING {
            self.countdown_ms -= STEP_MS;
            if self.countdown_ms <= 0 {
                self.end(w, holder, serial);
            }
        }
    }

    pub fn end(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        ai::finish_base(w, holder, serial);
        let action = ai::action(w, holder, serial);
        if let Some(finished) = columns_of(w, action).on_finished_action {
            ah::schedule_caused(w, holder, action.sibling(finished), OWN_DELAY, false, Some(holder));
        }
    }

    /// `action` is the run's action, whose columns it reads.
    pub fn damage(&mut self, w: &mut BattleWorld, action: ActionRef, damage: i32, hit_id: i32, crown_tower: bool) -> i32 {
        if damage < 1 || hit_id == 0 || self.counter != columns_of(w, action).attack_amount - 1 {
            return damage;
        }
        self.hits.insert(hit_id);
        damage + self.added(w, action, crown_tower)
    }

    pub fn attack_ended(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let action = ai::action(w, holder, serial);
        let columns = columns_of(w, action);
        let before = self.counter;
        self.counter = before + 1;
        if before == columns.attack_amount - 2 {
            // One short of the count's completion a Berserker stores its third entry's index, so the
            // completing hit lands with it; nothing else is done on this attack.
            if ao::action_row_name(w, self.owner).contains(BERSERKER) {
                ao::set_attack_sequence_index(w, self.owner, BERSERKER_INDEX, true);
            }
        } else if self.counter >= columns.attack_amount {
            if let Some(amount) = columns.attack_amount_action {
                ah::schedule_caused(w, holder, action.sibling(amount), OWN_DELAY, false, Some(holder));
            }
            self.counter = 0;
        }
        self.hits.clear();
    }

    pub fn projectile_copy(&self, w: &mut BattleWorld, action: ActionRef, projectile: EntityRef) -> Option<GiantBufferBuffRun> {
        let attack_amount = columns_of(w, action).attack_amount;
        if self.counter != attack_amount - 1 {
            return None;
        }
        let mut copy = GiantBufferBuffRun::new(projectile);
        copy.on_projectile = true;
        copy.packed_level = self.packed_level;
        copy.rarity = self.rarity;
        copy.source = ao::action_id(w, self.owner);
        copy.counter = attack_amount - 1;
        copy.phase = RUNNING;
        Some(copy)
    }

    pub fn added(&self, w: &mut BattleWorld, action: ActionRef, crown_tower: bool) -> i32 {
        let columns = columns_of(w, action);
        let base = if crown_tower { columns.added_crown_tower_damage } else { columns.added_damage };
        let multipliers =
            if self.on_projectile { &columns.projectile_multipliers } else { &columns.character_multipliers };
        let multiplier =
            multipliers.get(&ao::action_row_name(w, self.owner)).copied().unwrap_or(NO_MULTIPLIER);
        let product = fixed_math::s32(i64::from(base) * i64::from(multiplier));
        let value = product / 1000;
        level_scaling::scale(
            &ScalingGlobals::standard(),
            value,
            self.packed_level,
            ScalingMode::CardDamage,
            self.rarity.as_ref(),
        )
    }
}
