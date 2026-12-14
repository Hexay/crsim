//! A Boss Bandit ability: its warp, lock and release delays, the warp row and the dash wait; its
//! run and the Host it asks (the owner character).

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::action_instance::{self as instance, ActionInstance};
use crate::battle::action::action_owner;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::action_run::Run;
use crate::battle::action::battle_action::{Action, ActionId};
use crate::battle::target_locks::TargetLocks;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_entity as ch;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state;

const STEP_MS: i32 = 50;
const CHANNEL: i32 = 0;
const PRIORITY: i32 = 1000;
const FLAGS: i32 = 2;

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "BossBanditAbility$Columns",
    rename_all = "camelCase"
)]
pub struct BossBanditAbilityColumns {
    pub warp_delay_ms: i32,
    pub lock_delay_ms: i32,
    pub release_lock_delay_ms: i32,
    pub warp_action: ActionId,
    pub wait_for_dash_to_finish: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "BossBanditAbility", rename_all = "camelCase")]
pub struct BossBanditAbility {
    pub row: ActionRow,
    pub columns: BossBanditAbilityColumns,
}

impl BossBanditAbility {
    pub fn new(row: ActionRow, columns: BossBanditAbilityColumns) -> Self {
        BossBanditAbility { row, columns }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        holder: EntityRef,
        _instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let owner = action_holder::owner(w, holder).expect("a Boss Bandit ability runs on an owner");
        let host = action_owner::boss_bandit_host(w, owner, me);
        let tick = host_tick(w, host);
        let c = &self.columns;
        // Milliseconds to steps divide toward zero, as the start does.
        let run = BossBanditAbilityRun::new(
            host,
            c.warp_delay_ms / STEP_MS + tick,
            c.lock_delay_ms / STEP_MS + tick,
        );
        let mut requests = Vec::new();
        // A lock delay within one step either way asks for the lock at once.
        if (c.lock_delay_ms.wrapping_add(49) as u32) <= 98 {
            // A pull claim is a channel-0 lock in libg (0x1199c54), so the request fails unqueued (0x13044c8).
            let claimed = w.claims.get(&host).is_some_and(|&held| held > w.tick);
            let id = host_id(w, host);
            requests.push(!claimed && host_locks(w, host).request(id, id, CHANNEL, PRIORITY, FLAGS));
        }
        let phase = action_holder::pass_phase(w, holder);
        host_started(w, host, me, phase, run.warp_tick, run.lock_tick, &requests);
        Some(ActionInstance::new(w, me, Run::BossBanditAbilityRun(Box::new(run))))
    }
}

pub fn host_tick(w: &BattleWorld, host: EntityRef) -> i32 {
    ch::boss_bandit_tick(w, host)
}

pub fn host_id(w: &BattleWorld, host: EntityRef) -> i32 {
    ch::boss_bandit_id(w, host)
}

pub fn host_locks(w: &mut BattleWorld, host: EntityRef) -> &mut TargetLocks {
    ch::boss_bandit_locks(w, host)
}

pub fn host_state(w: &BattleWorld, host: EntityRef) -> i32 {
    ch::boss_bandit_state(w, host)
}

#[allow(clippy::too_many_arguments)]
pub fn host_started(
    w: &mut BattleWorld,
    host: EntityRef,
    action: ActionRef,
    phase: i32,
    warp_tick: i32,
    lock_tick: i32,
    requests: &[bool],
) {
    ch::boss_bandit_started(w, host, action, phase, warp_tick, lock_tick, requests);
}

/// (CharacterEntity:5003)
pub fn host_stepped(w: &mut BattleWorld, host: EntityRef, locked: bool, release_ms: i32, calls: &[String]) {
    ch::boss_bandit_stepped(w, host, locked, release_ms, calls);
}

/// `BossBanditAbility.Run`; `host` is the owner (its Host).
#[derive(Clone, Debug, Default)]
pub struct BossBanditAbilityRun {
    pub host: EntityRef,
    pub warp_tick: i32,
    pub lock_tick: i32,
    pub locked: bool,
    pub release_ms: i32,
}

impl BossBanditAbilityRun {
    pub fn new(host: EntityRef, warp_tick: i32, lock_tick: i32) -> Self {
        BossBanditAbilityRun { host, warp_tick, lock_tick, locked: false, release_ms: 0 }
    }

    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let locked_before = self.locked;
        let release_before = self.release_ms;
        let mut calls = Vec::new();
        self.step(w, holder, serial, &mut calls);
        if self.locked != locked_before
            || self.release_ms != release_before
            || instance::listed(w, holder, serial).finished
            || calls.iter().any(|c| c.starts_with("request"))
        {
            host_stepped(w, self.host, self.locked, self.release_ms, &calls);
        }
    }

    pub fn step(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32, calls: &mut Vec<String>) {
        let host = self.host;
        if self.release_ms >= 1 {
            let before = self.release_ms;
            self.release_ms = before - STEP_MS;
            if before > STEP_MS {
                return;
            }
            instance::finish_base(w, holder, serial);
            // The finish hook queues the release, which the next pre-pass acts on.
            let id = host_id(w, host);
            host_locks(w, host).release(id, id, CHANNEL);
            calls.push("finish".to_owned());
            return;
        }
        let tick = host_tick(w, host);
        if !self.locked {
            if tick < self.lock_tick {
                return;
            }
            let id = host_id(w, host);
            let claim = host_locks(w, host).claim(id, id, CHANNEL);
            calls.push(format!("claim {claim}"));
            if !claim {
                let request = host_locks(w, host).request(id, id, CHANNEL, PRIORITY, FLAGS);
                calls.push(format!("request {request}"));
                return;
            }
            self.locked = true;
        }
        let action = instance::action(w, holder, serial);
        let tree = w.tree(action.tree);
        let Action::BossBanditAbility(row) = tree.get(tree.resolve(action.id)) else {
            unreachable!("a BossBanditAbility run's action is a BossBanditAbility")
        };
        let columns = &row.columns;
        if columns.wait_for_dash_to_finish && host_state(w, host) == grid_entity_state::DASHING {
            return;
        }
        if tick < self.warp_tick {
            return;
        }
        // Scheduled from the run pass, outside every pending pass: the unit's phase-2 pass of the
        // tick takes it.
        let warp = action.sibling(columns.warp_action);
        action_holder::schedule_caused(w, holder, warp, OWN_DELAY, false, Some(holder));
        calls.push(format!("warp {}", tree.get(columns.warp_action).name()));
        self.release_ms = columns.release_lock_delay_ms;
    }
}
