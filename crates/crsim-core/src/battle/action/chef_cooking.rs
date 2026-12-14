//! The Royal Chef's cooking: a bar that fills over time and throws a pancake buff at a friend.

use std::sync::Arc;

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder as ah;
use crate::battle::action::action_instance::{self as ai, ActionInstance};
use crate::battle::action::action_owner as ao;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::action_run::Run;
use crate::battle::action::cooking_host as host;
use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::projectile::projectile_data::ProjectileData;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

const STEP_MS: i32 = 50;
const BAR_SCALE: i32 = 20;
const SKIPPED_STATE: i32 = 6;
const NONE: i32 = -1;

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "ChefCooking$Columns",
    rename_all = "camelCase"
)]
pub struct Columns {
    pub start_cooking_delay_ms: i32,
    pub contribution_needed: i32,
    pub contribution_baseline: i32,
    pub contribution_idle: i32,
    pub contribution_attacking: i32,
    pub contribution_destroyed: i32,
    pub target_filter: Option<Arc<GameObjectFilter>>,
    pub min_current_hp_threshold: i32,
    pub min_current_hp_percentage: i32,
    pub min_max_hp_threshold: i32,
    pub deprioritize_buffed: bool,
    pub buff_projectile: Arc<ProjectileData>,
    pub pancake_throw_delay_ms: i32,
    pub pancake_start_offset: i32,
    pub pancake_throw_delay_threshold_ms: i32,
    pub wait_pancake_throw_after_attack_ms: i32,
    pub finish_when_both_towers_lost: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "ChefCooking", rename_all = "camelCase")]
pub struct ChefCooking {
    pub row: ActionRow,
    pub columns: Columns,
}

impl ChefCooking {
    pub fn new(row: ActionRow, columns: Columns) -> Self {
        ChefCooking { row, columns }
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
        let host = ao::cooking_host(w, owner);
        let run = ChefCookingRun::new(self, host);
        Some(ActionInstance::new(w, me, Run::ChefCookingRun(Box::new(run))))
    }
}

/// Its action is the ChefCooking whose columns it reads.
#[derive(Clone, Debug, Default)]
pub struct ChefCookingRun {
    /// The CookingHost (cooking_host fns): the owner.
    pub host: EntityRef,
    /// The enclosing action's columns, which the run reads.
    pub columns: Option<Columns>,
    pub full: i32,
    pub delay_ms: i32,
    pub bar: i32,
    pub tower_id: i32,
    pub throw_ms: i32,
    pub target_id: i32,
}

impl ChefCookingRun {
    pub fn new(cooking: &ChefCooking, host: EntityRef) -> Self {
        let columns = &cooking.columns;
        ChefCookingRun {
            host,
            columns: Some(columns.clone()),
            full: columns.contribution_needed * BAR_SCALE,
            delay_ms: columns.start_cooking_delay_ms,
            bar: 0,
            tower_id: NONE,
            throw_ms: -1,
            target_id: NONE,
        }
    }

    fn columns(&self) -> &Columns {
        self.columns.as_ref().expect("a run made by its action")
    }

    pub fn bar(&self) -> i32 {
        self.bar
    }

    pub fn full_bar(&self) -> i32 {
        self.full
    }

    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        if self.delay_ms >= 1 {
            self.delay_ms -= STEP_MS;
            return;
        }
        if self.throw_ms >= 0 {
            let old = self.throw_ms;
            self.throw_ms = old - STEP_MS;
            // The countdown is compared unsigned: a throw goes on the step that finds 50 or less.
            if (old as u32) > (STEP_MS as u32) {
                return;
            }
            if self.target_id == NONE {
                self.target_id = self.choose_target(w, holder, serial);
                if self.target_id == NONE {
                    return;
                }
            }
            self.throw_ms = -1;
            if !host::found(w, self.host, self.tower_id) {
                return;
            }
            let (projectile, offset) =
                (self.columns().buff_projectile.clone(), self.columns().pancake_start_offset);
            host::throw_at(w, self.host, &projectile, self.tower_id, self.target_id, offset);
            self.bar -= self.full;
            return;
        }
        let mut add = self.columns().contribution_baseline;
        let towers = host::towers(w, self.host);
        for &tower in &towers {
            let contribution = if host::attacking(w, self.host, tower) {
                self.columns().contribution_attacking
            } else {
                self.columns().contribution_idle
            };
            add += host::scaled(w, self.host, tower, contribution);
        }
        let count = towers.len() as i32;
        if count == 0 && self.columns().finish_when_both_towers_lost {
            ai::finish_base(w, holder, serial);
            return;
        }
        if self.bar >= self.full {
            self.try_throw(w, holder, serial);
            return;
        }
        self.bar = self.bar + add + self.columns().contribution_destroyed * (2 - count);
    }

    pub fn object_left(&mut self, _w: &mut BattleWorld, _holder: EntityRef, _serial: u32, left_id: i32) {
        if left_id == self.target_id {
            self.target_id = NONE;
        }
    }

    pub fn try_throw(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let target = self.choose_target(w, holder, serial);
        if target == NONE {
            return;
        }
        let tower = self.choose_tower(w, holder, serial, target);
        if tower == NONE || !host::found(w, self.host, tower) {
            return;
        }
        let columns = self.columns();
        if !host::throw_allowed(
            w,
            self.host,
            tower,
            columns.wait_pancake_throw_after_attack_ms,
            columns.pancake_throw_delay_threshold_ms,
        ) {
            return;
        }
        self.target_id = target;
        self.tower_id = tower;
        self.throw_ms = self.columns().pancake_throw_delay_ms;
        host::turn(w, self.host, tower, target);
    }

    pub fn choose_target(&mut self, w: &mut BattleWorld, _holder: EntityRef, _serial: u32) -> i32 {
        let columns = self.columns().clone();
        let Some(filter) = columns.target_filter.as_ref() else {
            return NONE;
        };
        let buff = columns.buff_projectile.target_buff.as_deref();
        let mut best = NONE;
        let mut best_current = 0;
        let mut best_buffs = i32::MAX;
        for id in host::candidates(w, self.host, filter) {
            if host::state(w, self.host, id) == SKIPPED_STATE || !host::has_hit_points(w, self.host, id) {
                continue;
            }
            let maximum = host::maximum(w, self.host, id);
            if maximum <= host::scaled_threshold(w, self.host, id, columns.min_max_hp_threshold) {
                continue;
            }
            let current = host::current(w, self.host, id);
            if current <= host::scaled_threshold(w, self.host, id, columns.min_current_hp_threshold) {
                continue;
            }
            if current * 100 / maximum < columns.min_current_hp_percentage {
                continue;
            }
            let buffs = match buff {
                None => 0,
                Some(buff) => host::buff_count(w, self.host, id, buff),
            };
            if columns.deprioritize_buffed && buffs > best_buffs {
                continue;
            }
            if current > best_current || (columns.deprioritize_buffed && buffs < best_buffs) {
                best = id;
                best_current = current;
                best_buffs = buffs;
            }
        }
        best
    }

    pub fn choose_tower(&mut self, w: &mut BattleWorld, _holder: EntityRef, _serial: u32, target: i32) -> i32 {
        let mut best = NONE;
        let mut best_distance = i32::MAX;
        let mut best_attacking = true;
        for tower in host::towers(w, self.host) {
            let distance = host::squared_distance(w, self.host, tower, target);
            let attacking = host::attacking(w, self.host, tower);
            if (distance < best_distance && attacking == best_attacking) || (!attacking && best_attacking) {
                best = tower;
                best_distance = distance;
                best_attacking = attacking;
            }
        }
        best
    }
}
