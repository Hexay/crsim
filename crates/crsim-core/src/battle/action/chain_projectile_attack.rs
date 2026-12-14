//! An attack whose projectile hops from target to target along a chain of filters; its host is
//! the owner (action/chain_attack_host.rs).

use std::sync::Arc;

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder as ah;
use crate::battle::action::action_instance::{self as ai, ActionInstance};
use crate::battle::action::action_owner as ao;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::action_run::Run;
use crate::battle::action::battle_action::{Action, ActionTree};
use crate::battle::action::chain_attack_host as host;
use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::math::fixed_math;

const STEP_MS: i32 = 50;

pub const NONE: i32 = -1;

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "ChainProjectileAttack$Columns",
    rename_all = "camelCase"
)]
pub struct Columns {
    pub projectiles: Vec<String>,
    pub chain_range: i32,
    pub chain_targets: Vec<Arc<GameObjectFilter>>,
    pub max_chain_length: i32,
    pub repeat_targets: bool,
    pub deprioritize_repeat_targets: bool,
    pub max_remembered: i32,
    pub max_time_ms: i32,
    pub chain_delays_ms: Vec<i32>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "ChainProjectileAttack",
    rename_all = "camelCase"
)]
pub struct ChainProjectileAttack {
    pub row: ActionRow,
    pub columns: Columns,
}

impl ChainProjectileAttack {
    pub fn new(row: ActionRow, columns: Columns) -> Self {
        ChainProjectileAttack { row, columns }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        holder: EntityRef,
        instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let owner = ah::owner(w, holder).expect("an owned holder");
        let host = ao::chain_attack_host(w, owner);
        let cause = match instigator {
            None => NONE,
            Some(i) => {
                let cause_owner = ah::owner(w, i).expect("an owned holder");
                ao::action_id(w, cause_owner)
            }
        };
        let run = ChainProjectileAttackRun::new(w, me, host, cause);
        Some(ActionInstance::new(w, me, Run::ChainProjectileAttackRun(Box::new(run))))
    }
}

/// The run's action, read from its tree.
fn attack_of(tree: &ActionTree, attack: ActionRef) -> &ChainProjectileAttack {
    match tree.get(tree.resolve(attack.id)) {
        Action::ChainProjectileAttack(a) => a,
        _ => unreachable!("a ChainProjectileAttack run of another action"),
    }
}

/// `ChainProjectileAttack.Run`: the hops of one chain. `attack` is the run's action; the
/// launched and remembered lists are the pub fields.
#[derive(Clone, Debug, Default)]
pub struct ChainProjectileAttackRun {
    pub attack: ActionRef,
    pub host: EntityRef,
    pub instigator_id: i32,
    pub projectile_id: i32,
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub hops: i32,
    pub time_ms: i32,
    pub hop_timer_ms: i32,
    pub remembered: Vec<i32>,
    pub previous: Vec<i32>,
    pub launched: Vec<i32>,
}

impl ChainProjectileAttackRun {
    pub fn new(w: &mut BattleWorld, attack: ActionRef, host: EntityRef, instigator_id: i32) -> Self {
        let x = host::owner_x(w, host);
        let y = host::owner_y(w, host);
        let z = host::owner_z(w, host);
        ChainProjectileAttackRun {
            attack,
            host,
            instigator_id,
            projectile_id: NONE,
            x,
            y,
            z,
            hops: 0,
            time_ms: 0,
            // Starts stopped: the first search waits until the first hop's projectile has gone.
            hop_timer_ms: -1,
            remembered: Vec::new(),
            previous: Vec::new(),
            launched: Vec::new(),
        }
    }

    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let tree = w.tree(self.attack.tree);
        let columns = &attack_of(&tree, self.attack).columns;
        if self.hops == 0 {
            if self.instigator_id == NONE || !host::live(w, self.host, self.instigator_id) {
                ai::finish(w, holder, serial);
                return;
            }
            self.hop(w, holder, serial, self.instigator_id);
            self.time_ms += STEP_MS;
            return;
        }
        if host::attacking_or_no_attack(w, self.host)
            || !host::targeting_on(w, self.host)
            || (columns.max_chain_length != -1 && self.hops >= columns.max_chain_length)
            || (columns.max_time_ms != -1 && self.time_ms >= columns.max_time_ms)
        {
            ai::finish(w, holder, serial);
            host::attack_ended(w, self.host);
            return;
        }
        if self.projectile_id != NONE {
            if !host::live(w, self.host, self.projectile_id) {
                self.hop_timer_ms = 0;
                self.projectile_id = NONE;
            } else {
                let aim = host::projectile_aim(w, self.host, self.projectile_id);
                self.x = aim[0];
                self.y = aim[1];
                self.z = aim[2];
            }
        }
        let delays = &columns.chain_delays_ms;
        let delay = if delays.is_empty() {
            0
        } else {
            delays[(self.hops.min(delays.len() as i32) - 1) as usize]
        };
        if self.hop_timer_ms >= delay {
            self.search(w, holder, serial);
            self.hop_timer_ms = -1;
        } else if self.hop_timer_ms >= 0 {
            self.hop_timer_ms += host::time_step(w, self.host, STEP_MS);
        }
        self.time_ms += STEP_MS;
    }

    pub fn hop(&mut self, w: &mut BattleWorld, _holder: EntityRef, _serial: u32, target: i32) {
        let tree = w.tree(self.attack.tree);
        let columns = &attack_of(&tree, self.attack).columns;
        let projectiles = &columns.projectiles;
        let count = projectiles.len() as i32;
        if self.hops == 0 {
            self.projectile_id = host::launch_from_owner(w, self.host, &projectiles[0], target);
        } else {
            let row = &projectiles[(if self.hops < count { self.hops } else { count - 1 }) as usize];
            self.projectile_id = host::launch_from(w, self.host, row, target, self.x, self.y, self.z);
        }
        self.launched.push(self.projectile_id);
        self.x = host::x(w, self.host, target);
        self.y = host::y(w, self.host, target);
        self.z = host::z(w, self.host, target);
        self.remembered.push(target);
        let max = columns.max_remembered;
        if max != -1 && self.remembered.len() as i32 > max {
            self.remembered.remove(0);
        }
        self.previous.clear();
        self.previous.push(target);
        self.hops += 1;
    }

    pub fn search(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let tree = w.tree(self.attack.tree);
        let columns = &attack_of(&tree, self.attack).columns;
        let reach = columns.chain_range + if self.hops != 0 { 0 } else { host::owner_radius(w, self.host) };
        let filters = &columns.chain_targets;
        let filter = &filters[(self.hops.min(filters.len() as i32) - 1) as usize];
        let previous_only = columns.repeat_targets && !columns.deprioritize_repeat_targets;
        let excluded = if previous_only { self.previous.clone() } else { self.remembered.clone() };
        let mut found = self.find(w, reach, filter, &excluded);
        if found == NONE && columns.deprioritize_repeat_targets {
            let previous = self.previous.clone();
            found = self.find(w, reach, filter, &previous);
        }
        if found != NONE {
            self.hop(w, holder, serial, found);
            return;
        }
        ai::finish(w, holder, serial);
    }

    pub fn find(&self, w: &mut BattleWorld, reach: i32, filter: &GameObjectFilter, excluded: &[i32]) -> i32 {
        let mut best = NONE;
        let mut best_distance = i32::MAX;
        for id in host::centre_query(w, self.host, self.x, self.y, reach, filter) {
            if excluded.contains(&id) {
                continue;
            }
            let d = (fixed_math::squared_distance(
                host::x(w, self.host, id),
                host::y(w, self.host, id),
                self.x,
                self.y,
            ) - host::priority(w, self.host, id))
            .max(0);
            if d < best_distance {
                best = id;
                best_distance = d;
            }
        }
        best
    }
}
