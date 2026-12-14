//! The evolved Hunter's net: on a cooldown, a trap projectile at a target its filter finds.

use std::sync::Arc;

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder as ah;
use crate::battle::action::action_instance::{self as ai, ActionInstance};
use crate::battle::action::action_owner as ao;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::action_run::Run;
use crate::battle::action::battle_action::{Action, ActionId};
use crate::battle::action::net_attack_host as host;
use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::math::fixed_math;

pub const NONE: i32 = -1;
const STEP: i32 = 100;
const LOCK_CHANNEL: i32 = 0;

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "HunterNetAttack$Columns",
    rename_all = "camelCase"
)]
pub struct Columns {
    pub cooldown_ms: i32,
    pub initial_cooldown_ms: i32,
    pub range: i32,
    pub projectile: String,
    pub projectile_start_z: i32,
    pub projectile_start_extra_radius: i32,
    pub target_filter: Arc<GameObjectFilter>,
    pub trap_cast_time_ms: i32,
    pub forbid_if_attack_within_ms: i32,
    pub forbid_if_attacked_in_ms: i32,
    pub on_cooldown_ready: Option<ActionId>,
    pub on_shot: Option<ActionId>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "HunterNetAttack", rename_all = "camelCase")]
pub struct HunterNetAttack {
    pub row: ActionRow,
    pub columns: Columns,
}

impl HunterNetAttack {
    pub fn new(row: ActionRow, columns: Columns) -> Self {
        HunterNetAttack { row, columns }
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
        let host = ao::net_attack_host(w, owner);
        let run = HunterNetAttackRun::new(self, host);
        Some(ActionInstance::new(w, me, Run::HunterNetAttackRun(Box::new(run))))
    }
}

/// The run's action and its columns, read from the instance's tree.
fn attack_of(w: &mut BattleWorld, holder: EntityRef, serial: u32) -> (ActionRef, Columns) {
    let me = ai::action(w, holder, serial);
    let tree = w.tree(me.tree);
    match tree.get(tree.resolve(me.id)) {
        Action::HunterNetAttack(a) => (me, a.columns.clone()),
        _ => unreachable!("a HunterNetAttack run of another action"),
    }
}

/// `attack` is the instance's action.
#[derive(Clone, Debug, Default)]
pub struct HunterNetAttackRun {
    /// The NetAttackHost (net_attack_host fns): the owner.
    pub host: EntityRef,
    pub cooldown_ms: i32,
    pub cast_ms: i32,
    pub target_id: i32,
    pub shots: Vec<i32>,
}

impl HunterNetAttackRun {
    pub fn new(attack: &HunterNetAttack, host: EntityRef) -> Self {
        HunterNetAttackRun {
            host,
            cooldown_ms: attack.columns.initial_cooldown_ms,
            cast_ms: 0,
            target_id: NONE,
            shots: Vec::new(),
        }
    }

    pub fn shots(&self) -> Vec<i32> {
        self.shots.clone()
    }

    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        if host::no_attack(w, self.host) {
            return;
        }
        let scaled = host::time_step(w, self.host, STEP);
        if scaled < 1 {
            return;
        }
        let step = scaled >> 1;
        let (me, columns) = attack_of(w, holder, serial);
        if self.cast_ms >= 1 {
            self.cast_ms = 0.max(self.cast_ms - step);
            if self.cast_ms > 0 {
                return;
            }
            if self.target_id == NONE {
                self.target_id = self.find(w, holder, serial);
                if self.target_id == NONE {
                    return;
                }
            }
            if self.shoot(w, holder, serial, self.target_id) {
                self.cooldown_ms = columns.cooldown_ms;
                self.target_id = NONE;
            }
            return;
        }
        if self.cooldown_ms >= 1 {
            self.cooldown_ms = 0.max(self.cooldown_ms - step);
            if self.cooldown_ms == 0
                && let Some(ready) = columns.on_cooldown_ready
            {
                host::schedule(w, self.host, me.sibling(ready));
            }
            return;
        }
        if host::targeting_on(w, self.host) {
            if host::loaded_ms(w, self.host) <= columns.forbid_if_attacked_in_ms {
                return;
            }
            let hit_speed = host::hit_speed_ms(w, self.host);
            let time = host::attack_time_ms(w, self.host);
            // As the division instruction answers, 0 for a zero divisor.
            let whole = if hit_speed == 0 { 0 } else { time / hit_speed * hit_speed };
            if hit_speed + (whole - time) <= columns.forbid_if_attack_within_ms {
                return;
            }
        }
        self.target_id = self.find(w, holder, serial);
        if self.target_id == NONE {
            return;
        }
        self.cast_ms = columns.trap_cast_time_ms.max(1);
    }

    pub fn object_left(&mut self, _w: &mut BattleWorld, _holder: EntityRef, _serial: u32, left_id: i32) {
        if left_id == self.target_id {
            self.target_id = NONE;
        }
    }

    pub fn find(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) -> i32 {
        let (_, columns) = attack_of(w, holder, serial);
        let x = host::owner_x(w, self.host);
        let y = host::owner_y(w, self.host);
        let mut ordered: Vec<i32> = Vec::new();
        let mut distances: Vec<i32> = Vec::new();
        let radius = columns.range + host::owner_radius(w, self.host);
        for id in host::query(w, self.host, radius, &columns.target_filter) {
            let d = fixed_math::squared_distance(host::x(w, self.host, id), host::y(w, self.host, id), x, y);
            let mut at = 0;
            while at < distances.len() && d >= distances[at] {
                at += 1;
            }
            ordered.insert(at, id);
            distances.insert(at, d);
        }
        for id in ordered {
            if !host::held_by_other(w, self.host, id, LOCK_CHANNEL) {
                return id;
            }
        }
        NONE
    }

    pub fn shoot(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32, target: i32) -> bool {
        let (me, columns) = attack_of(w, holder, serial);
        let mut line = [
            host::x(w, self.host, target) - host::owner_x(w, self.host),
            host::y(w, self.host, target) - host::owner_y(w, self.host),
        ];
        fixed_math::normalize(&mut line, host::owner_radius(w, self.host) + columns.projectile_start_extra_radius);
        let x = host::owner_x(w, self.host) + line[0];
        let y = host::owner_y(w, self.host) + line[1];
        let net = host::launch(w, self.host, &columns.projectile, target, x, y, columns.projectile_start_z);
        if net == NONE {
            return false;
        }
        self.shots.push(net);
        if let Some(shot) = columns.on_shot {
            host::schedule(w, self.host, me.sibling(shot));
        }
        true
    }
}
