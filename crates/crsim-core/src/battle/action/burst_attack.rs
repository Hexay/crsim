//! The Dagger Duchess's charge counter: spends a charge on every attack that lands, recharges
//! while the tower is idle and moves its attack sequence index to fit the charges left.
//! The Host's calls are `host_*` fns over the host's handle (a WorldEntity).

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder as ah;
use crate::battle::action::action_instance::{self as ai, ActionInstance};
use crate::battle::action::action_owner as ao;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::action_run::Run;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::world_entity as we;
use crate::pathfinding::grid_entities::EntityRef;

const STEP_MS: i32 = 50;
const CHARGES_CLEARING_DEPLETION: i32 = 2;

#[derive(Clone, Debug, Default, Serialize)]
#[serde(tag = "$class", rename = "BurstAttack$Columns", rename_all = "camelCase")]
pub struct Columns {
    pub max_charge_count: i32,
    pub recharge_time_ms: i32,
    pub recharge_increment: i32,
    pub attack_sequence_indices: Vec<i32>,
    pub depleted_attack_sequence_index: i32,
    pub no_attack_tag: i64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "BurstAttack", rename_all = "camelCase")]
pub struct BurstAttack {
    pub columns: Columns,
    pub row: ActionRow,
}

impl BurstAttack {
    pub fn new(row: ActionRow, columns: Columns) -> Self {
        BurstAttack { columns, row }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        holder: EntityRef,
        _instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let owner = ah::owner(w, holder).expect("an owned holder");
        let host = ao::burst_attack_host(w, owner, me);
        let run = BurstAttackRun::new(host, self.columns.clone());
        Some(ActionInstance::new(w, me, Run::BurstAttackRun(Box::new(run))))
    }
}

pub fn host_targeting_active(w: &BattleWorld, host: EntityRef) -> bool {
    we::burst_attack_targeting_active(w, host)
}

pub fn host_attack_timer_ms(w: &BattleWorld, host: EntityRef) -> i32 {
    we::burst_attack_attack_timer_ms(w, host)
}

pub fn host_time_step(w: &mut BattleWorld, host: EntityRef, step_ms: i32) -> i32 {
    we::burst_attack_time_step(w, host, step_ms)
}

pub fn host_set_attack_sequence_index(w: &mut BattleWorld, host: EntityRef, index: i32) {
    we::burst_attack_set_attack_sequence_index(w, host, index);
}

/// `BurstAttack.Run`: the charges, the recharge and the depletion.
#[derive(Clone, Debug, Default)]
pub struct BurstAttackRun {
    pub host: EntityRef,
    pub columns: Columns,
    pub charges: i32,
    pub recharge_ms: i32,
    pub depleted: bool,
}

impl BurstAttackRun {
    pub fn new(host: EntityRef, columns: Columns) -> Self {
        let charges = columns.max_charge_count;
        BurstAttackRun { host, columns, charges, recharge_ms: 0, depleted: false }
    }

    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let active = host_targeting_active(w, self.host);
        let attacking = active && host_attack_timer_ms(w, self.host) > 0;
        if attacking || self.charges >= self.columns.max_charge_count {
            self.recharge_ms = 0;
        } else {
            self.recharge_ms += host_time_step(w, self.host, STEP_MS);
            if self.recharge_ms > self.columns.recharge_time_ms {
                let raised = self.charges + self.columns.recharge_increment;
                self.charges = self.columns.max_charge_count.min(raised);
                if self.charges >= CHARGES_CLEARING_DEPLETION {
                    self.depleted = false;
                }
                self.recharge_ms = if raised < self.columns.max_charge_count {
                    self.recharge_ms - self.columns.recharge_time_ms
                } else {
                    0
                };
            }
        }
        if self.charges == 0 {
            ai::add_tags(w, holder, serial, self.columns.no_attack_tag);
        } else {
            ai::clear_tags(w, holder, serial, self.columns.no_attack_tag);
        }
        let indices = &self.columns.attack_sequence_indices;
        if !active || indices.is_empty() {
            return;
        }
        let index = if self.depleted {
            self.columns.depleted_attack_sequence_index
        } else {
            let at = if self.charges > 1 {
                (self.charges - 1).min(indices.len() as i32 - 1)
            } else {
                0
            };
            indices[at as usize]
        };
        host_set_attack_sequence_index(w, self.host, index);
    }

    pub fn attack_ended(&mut self, _w: &mut BattleWorld, _holder: EntityRef, _serial: u32) {
        if self.charges <= 0 {
            return;
        }
        self.charges -= 1;
        self.depleted = self.columns.depleted_attack_sequence_index > 0 && self.charges == 0;
    }
}
