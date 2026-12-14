//! The Goblin Hut's life state run: the finder, the keep test, the step's branches, the spawn
//! point and the spawn, logged through the owner's GoblinHutLife.

use super::{Columns, GoblinHutLifeState, GoblinHutLifeStateEvent, Memory};
use crate::battle::action::action_owner::name_of;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::battle_action::ActionId;
use crate::battle::action::goblin_hut_life as host;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::math::fixed_math;

const STEP_MS: i32 = 50;
const EDGE: i32 = 250;
const NO_TARGET: i32 = GoblinHutLifeState::NO_TARGET;

/// `GoblinHutLifeState.Run`; `host` is the owner (its GoblinHutLife).
#[derive(Clone, Debug, Default)]
pub struct GoblinHutLifeStateRun {
    pub host: EntityRef,
    /// The enclosing action and its columns, which the run reads; `begin`
    /// runs before the instance is listed, so the run keeps its own action.
    pub action: ActionRef,
    pub columns: Option<Columns>,
    pub timer_ms: i32,
    pub target: i32,
    pub lost: bool,
    pub count: i32,
    pub calls: Vec<String>,
}

impl GoblinHutLifeStateRun {
    pub fn new(host: EntityRef) -> Self {
        GoblinHutLifeStateRun {
            host,
            action: ActionRef::default(),
            columns: None,
            timer_ms: 0,
            target: NO_TARGET,
            lost: false,
            count: 0,
            calls: Vec::new(),
        }
    }

    fn columns(&self) -> &Columns {
        self.columns.as_ref().expect("a run made by its action")
    }

    fn sibling(&self, id: Option<ActionId>) -> Option<ActionRef> {
        id.map(|id| self.action.sibling(id))
    }

    pub fn memory(&self) -> Memory {
        Memory { timer_ms: self.timer_ms, target: self.target, lost: self.lost, count: self.count }
    }

    pub fn begin(&mut self, w: &mut BattleWorld) {
        self.calls.clear();
        let found = self.find(w);
        if found != NO_TARGET {
            self.target = found;
            self.schedule(w, self.sibling(self.columns().on_start_spawning_action));
            self.spawn(w);
        } else {
            self.schedule(w, self.sibling(self.columns().on_start_waiting_action));
            self.lost = false;
            self.timer_ms = 0;
            self.target = NO_TARGET;
        }
        let event = GoblinHutLifeStateEvent::Stepped {
            start: true,
            before: None,
            calls: self.calls.clone(),
            after: self.memory(),
        };
        host::log(w, self.host, event);
    }

    pub fn update(&mut self, w: &mut BattleWorld, _holder: EntityRef, _serial: u32) {
        let before = self.memory();
        self.calls.clear();
        self.step(w);
        let event = GoblinHutLifeStateEvent::Stepped {
            start: false,
            before: Some(before),
            calls: self.calls.clone(),
            after: self.memory(),
        };
        host::log(w, self.host, event);
    }

    fn step(&mut self, w: &mut BattleWorld) {
        if !host::active(w, self.host) {
            self.target = NO_TARGET;
            self.lost = true;
            self.calls.push("inactive".to_string());
            return;
        }
        if self.target == NO_TARGET && !self.lost {
            let found = self.find(w);
            if found == NO_TARGET {
                return;
            }
            self.target = found;
            self.schedule(w, self.sibling(self.columns().on_start_spawning_action));
            self.spawn(w);
            return;
        }
        self.timer_ms += host::spawn_speed(w, self.host, STEP_MS);
        if self.lost {
            let found = self.find(w);
            if found != NO_TARGET {
                self.lost = false;
                self.target = found;
            } else if self.timer_ms >= self.columns().spawn_interval_ms {
                self.schedule(w, self.sibling(self.columns().on_start_waiting_action));
                self.lost = false;
                self.timer_ms = 0;
                self.target = NO_TARGET;
                return;
            }
        } else if !self.keep(w) {
            self.target = NO_TARGET;
            self.lost = true;
            self.calls.push("lost".to_string());
            return;
        }
        if self.timer_ms >= self.columns().spawn_interval_ms {
            self.spawn(w);
            self.timer_ms -= self.columns().spawn_interval_ms;
        }
        let tag = self.columns().toggle_effect_tag.as_deref().unwrap_or("null").to_string();
        self.calls.push(format!("tag {tag}"));
    }

    pub fn object_left(&mut self, w: &mut BattleWorld, _holder: EntityRef, _serial: u32, left_id: i32) {
        if left_id == self.target {
            let was_lost = self.lost;
            self.lost = true;
            if !was_lost {
                host::log(w, self.host, GoblinHutLifeStateEvent::TargetLeft { target: left_id });
            }
        }
    }

    fn schedule(&mut self, w: &mut BattleWorld, action: Option<ActionRef>) {
        let name = action.map_or_else(|| "null".to_string(), |a| name_of(w, a));
        self.calls.push(format!("schedule {name}"));
        host::schedule(w, self.host, action);
    }

    fn find(&mut self, w: &mut BattleWorld) -> i32 {
        let filter = self.columns().object_filter.clone();
        let reach = host::reach(w, self.host);
        let listed = host::query(w, self.host, reach, &filter);
        let mut best = NO_TARGET;
        let mut best_distance = i32::MAX;
        for &id in &listed {
            if !host::valid(w, self.host, id) {
                continue;
            }
            let dx = host::owner_x(w, self.host) - host::x(w, self.host, id);
            let dy = host::owner_y(w, self.host) - host::y(w, self.host, id);
            let distance = dx * dx + dy * dy;
            if distance < best_distance {
                best = id;
                best_distance = distance;
            }
        }
        if !listed.is_empty() {
            host::log(w, self.host, GoblinHutLifeStateEvent::Found { listed, found: best });
        }
        best
    }

    fn keep(&mut self, w: &mut BattleWorld) -> bool {
        if !host::live(w, self.host, self.target) {
            panic!("the kept target {} left unnoticed", self.target);
        }
        let reach = host::radius(w, self.host, self.target) + host::reach(w, self.host);
        let squared = fixed_math::guarded_sum_of_squares(
            host::x(w, self.host, self.target) - host::owner_x(w, self.host),
            host::y(w, self.host, self.target) - host::owner_y(w, self.host),
        );
        if squared > reach * reach {
            return false;
        }
        host::valid(w, self.host, self.target)
    }

    fn spawn(&mut self, w: &mut BattleWorld) {
        let mut i = 0;
        while i < self.columns().spawn_number {
            self.calls.push(format!("spawn {} {}", i, self.count));
            // GoblinHutLifeState spawn loop 0x12dd160 turns the owner toward the target before each spawn.
            host::face(w, self.host, self.target);
            let point = self.spawn_point(w, i);
            let at = host::relocated(w, self.host, point[0], point[1]);
            let event = GoblinHutLifeStateEvent::SpawnPoint {
                count: self.count,
                index: i,
                target: self.target,
                x: point[0],
                y: point[1],
                at_x: at[0],
                at_y: at[1],
            };
            host::log(w, self.host, event);
            let row = self.columns().spawn_data.clone();
            host::spawn(w, self.host, &row, at[0], at[1]);
            self.count += 1;
            i += 1;
        }
        self.schedule(w, self.sibling(self.columns().on_spawn_action));
    }

    fn spawn_point(&mut self, w: &mut BattleWorld, i: i32) -> [i32; 2] {
        let ox = host::owner_x(w, self.host);
        let oy = host::owner_y(w, self.host);
        let mut vec = [host::x(w, self.host, self.target) - ox, host::y(w, self.host, self.target) - oy];
        fixed_math::normalize(&mut vec, self.columns().spawn_offset);
        let n = self.columns().spawn_number;
        if n >= 2 {
            fixed_math::rotate1024(&mut vec, 45 - i * 90 / (n - 1));
        } else {
            fixed_math::rotate1024(&mut vec, 0);
        }
        if n == 1 {
            // Turned one way for a target to the right of the owner and the other for one to its left.
            let heading = fixed_math::angle_of_vector(vec[0], vec[1]);
            let sign = if !(91..271).contains(&heading) { -1 } else { 1 };
            let angle = self.columns().single_deploy_offset_angle * sign;
            fixed_math::rotate1024(&mut vec, if (self.count & 1) != 0 { -angle } else { angle });
        }
        let mut x = vec[0] + ox;
        let mut y = vec[1] + oy;
        let max_x = host::arena_width(w, self.host) * 500 - EDGE;
        let max_y = host::arena_height(w, self.host) * 500 - EDGE;
        x = x.max(EDGE).min(max_x);
        y = y.max(EDGE).min(max_y);
        [x, y]
    }
}
