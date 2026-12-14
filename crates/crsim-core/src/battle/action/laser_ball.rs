//! Dark Magic's laser ball: its detection, hit clock and the action list picked by count.
//! Its run steps the hit clock through the owner's LaserBallHost.

use std::sync::Arc;

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder;
use crate::battle::action::action_instance::{self as instance, ActionInstance};
use crate::battle::action::action_owner;
use crate::battle::action::action_run::Run;
use crate::battle::action::battle_action::Action;
use crate::battle::action::laser_ball_host;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;
use crate::battle::action::battle_action::ActionId;
use crate::battle::filter::game_object_filter::GameObjectFilter;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "LaserBall$Columns", rename_all = "camelCase")]
pub struct LaserBallColumns {
    pub detection_radius: i32,
    pub first_hit_delay_ms: i32,
    pub hit_frequency_ms: i32,
    pub hit_filter: Arc<GameObjectFilter>,
    pub max_unit_per_action_list: Vec<i32>,
    pub on_detected_unit_action_list: Vec<ActionId>,
}

impl LaserBallColumns {
    /// Copies the list; a missing element is an error.
    pub fn new(
        detection_radius: i32,
        first_hit_delay_ms: i32,
        hit_frequency_ms: i32,
        hit_filter: Arc<GameObjectFilter>,
        max_unit_per_action_list: Vec<i32>,
        on_detected_unit_action_list: Vec<Option<ActionId>>,
    ) -> Self {
        let on_detected_unit_action_list = on_detected_unit_action_list
            .into_iter()
            .map(|a| a.expect("NullPointer: a null action in the list"))
            .collect();
        LaserBallColumns {
            detection_radius,
            first_hit_delay_ms,
            hit_frequency_ms,
            hit_filter,
            max_unit_per_action_list,
            on_detected_unit_action_list,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "LaserBall", rename_all = "camelCase")]
pub struct LaserBall {
    pub row: ActionRow,
    pub columns: LaserBallColumns,
}

impl LaserBall {
    pub fn new(row: ActionRow, columns: LaserBallColumns) -> Self {
        LaserBall { row, columns }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        holder: EntityRef,
        _instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let owner = action_holder::owner(w, holder).expect("a laser ball's owner");
        let host = action_owner::laser_ball_host(w, owner);
        let run = LaserBallRun::new(
            host,
            self.columns.hit_frequency_ms - self.columns.first_hit_delay_ms,
        );
        let phase = action_holder::pass_phase(w, holder);
        laser_ball_host::laser_started(w, run.host, me, phase, run.timer_ms);
        Some(ActionInstance::new(w, me, Run::LaserBallRun(Box::new(run))))
    }

    pub fn pick(&self, count: i32) -> i32 {
        let caps = &self.columns.max_unit_per_action_list;
        for (i, &cap) in caps.iter().enumerate() {
            if cap >= count {
                return i as i32;
            }
        }
        caps.len() as i32
    }

    pub fn element(&self, index: i32) -> Option<ActionId> {
        let list = &self.columns.on_detected_unit_action_list;
        if list.is_empty() {
            return None;
        }
        Some(list[(index as usize).min(list.len() - 1)])
    }
}

const STEP_MS: i32 = 50;

/// `LaserBall.Run`; `host` is the owner (its LaserBallHost).
#[derive(Clone, Debug, Default)]
pub struct LaserBallRun {
    pub host: EntityRef,
    pub timer_ms: i32,
    pub ids: Vec<i32>,
}

impl LaserBallRun {
    pub fn new(host: EntityRef, timer_ms: i32) -> Self {
        LaserBallRun {
            host,
            timer_ms,
            ids: Vec::new(),
        }
    }

    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let me = instance::action(w, holder, serial);
        let tree = w.tree(me.tree);
        let Action::LaserBall(a) = tree.get(me.id) else {
            unreachable!("a LaserBall run's action is a LaserBall")
        };
        let columns = &a.columns;
        let before = self.timer_ms;
        self.ids.clear();
        let detected = laser_ball_host::detect(w, self.host, columns.detection_radius, &columns.hit_filter);
        self.ids.extend(detected);
        if self.timer_ms >= columns.hit_frequency_ms {
            self.timer_ms = 0;
            let index = a.pick(self.ids.len() as i32);
            let action = a.element(index).map(|id| me.sibling(id));
            let mut targets = Vec::new();
            if let Some(action) = action {
                for &id in &self.ids {
                    laser_ball_host::schedule(w, self.host, id, action);
                    targets.push(id);
                }
            }
            self.timer_ms += STEP_MS;
            let scheduled = if targets.is_empty() { None } else { action };
            laser_ball_host::laser_fired(
                w,
                self.host,
                me,
                self.ids.len() as i32,
                index,
                &targets,
                scheduled,
                before,
                self.timer_ms,
            );
            return;
        }
        self.timer_ms += STEP_MS;
    }
}
