//! A guard spawn: the guard's row, where it appears and charges to, its area effect and the tags
//! its run sets; the first run that makes the guard through its Maker, and the guard's run.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder as ah;
use crate::battle::action::action_instance::{self as ai, ActionInstance};
use crate::battle::action::action_owner::{self as ao, name_of};
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::action_run::Run;
use crate::battle::action::guard_host as host;
use crate::battle::unit::area_effect_entity::AreaEffectGuardMaker;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state;

const STEP_MS: i32 = 50;

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "SpawnGuard$Columns",
    rename_all = "camelCase"
)]
pub struct SpawnGuardColumns {
    pub spawn_data: String,
    pub appear_behind_at_distance: i32,
    pub target_radius: i32,
    pub spawn_aeo: Option<String>,
    pub guard_tags: i64,
    pub shadow_tag: i64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "SpawnGuard", rename_all = "camelCase")]
pub struct SpawnGuard {
    pub row: ActionRow,
    pub columns: SpawnGuardColumns,
}

impl SpawnGuard {
    pub fn new(row: ActionRow, columns: SpawnGuardColumns) -> Self {
        SpawnGuard { row, columns }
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
        let maker = ao::guard_maker(w, owner, me);
        let phase = ah::pass_phase(w, holder);
        maker_make_guard(w, maker, me, phase);
        let run = SpawnGuardFirstRun::new(maker);
        Some(ActionInstance::new(w, me, Run::SpawnGuardFirstRun(Box::new(run))))
    }

    pub fn guard_run(&self, w: &mut BattleWorld, me: ActionRef, host: EntityRef, x: i32, y: i32) -> ActionInstance {
        let mut run = GuardRun::new(host, x, y);
        run.columns = Some(self.columns.clone());
        let mut run = ActionInstance::new(w, me, Run::GuardRun(Box::new(run)));
        run.add_tags(self.columns.guard_tags | self.columns.shadow_tag);
        run
    }
}

/// The maker is always an area effect.
fn area_maker(w: &mut BattleWorld, host: EntityRef) -> AreaEffectGuardMaker<'_> {
    if w.as_aoe(host).is_none() {
        unreachable!("a {} is no guard maker", w.slot(host).class_name());
    }
    AreaEffectGuardMaker { w, me: host }
}

pub fn maker_make_guard(w: &mut BattleWorld, host: EntityRef, action: ActionRef, phase: i32) {
    area_maker(w, host).make_guard(action, phase);
}

pub fn maker_first_stepped(w: &mut BattleWorld, host: EntityRef, action: ActionRef) {
    area_maker(w, host).first_stepped(action);
}

/// `SpawnGuard.FirstRun`.
#[derive(Clone, Debug, Default)]
pub struct SpawnGuardFirstRun {
    /// The `Maker`: the owner.
    pub maker: EntityRef,
}

impl SpawnGuardFirstRun {
    pub fn new(maker: EntityRef) -> Self {
        SpawnGuardFirstRun { maker }
    }

    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        ai::finish_base(w, holder, serial);
        let action = ai::action(w, holder, serial);
        maker_first_stepped(w, self.maker, action);
    }
}

/// `SpawnGuard.GuardRun`.
#[derive(Clone, Debug, Default)]
pub struct GuardRun {
    /// The `GuardHost`: the guard.
    pub host: EntityRef,
    /// The enclosing action's columns, which the run reads.
    pub columns: Option<SpawnGuardColumns>,
    pub x: i32,
    pub y: i32,
    pub charging: bool,
    /// -1 for none (set by `new`).
    pub area: i32,
}

impl GuardRun {
    pub fn new(host: EntityRef, x: i32, y: i32) -> Self {
        GuardRun { host, columns: None, x, y, charging: false, area: -1 }
    }

    fn columns(&self) -> &SpawnGuardColumns {
        self.columns.as_ref().expect("a run made by its action")
    }

    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let mut calls = Vec::new();
        let phase = ah::pass_phase(w, holder);
        self.step(w, holder, serial, &mut calls, phase);
        let (tags, done) = {
            let listed = ai::listed(w, holder, serial);
            (listed.tags, listed.finished)
        };
        host::stepped(w, self.host, self.charging, tags, done, &calls);
    }

    pub fn object_left(&mut self, _w: &mut BattleWorld, _holder: EntityRef, _serial: u32, left_id: i32) {
        if left_id == self.area {
            self.area = -1;
        }
    }

    pub fn step(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32, calls: &mut Vec<String>, phase: i32) {
        let shadow = self.columns().shadow_tag;
        if host::state(w, self.host) == grid_entity_state::DEPLOYING {
            let left = host::deploy_countdown_ms(w, self.host);
            if left > STEP_MS {
                ai::add_tags(w, holder, serial, shadow);
                if self.charging {
                    self.charging_end(w, holder, serial, calls);
                }
                return;
            }
            ai::clear_tags(w, holder, serial, shadow);
        } else {
            ai::clear_tags(w, holder, serial, shadow);
        }
        // The run reads no push column: the area effect it makes pushes and hits.
        if let Some(aeo) = self.columns().spawn_aeo.clone()
            && self.area < 0
        {
            let action = ai::action(w, holder, serial);
            let name = name_of(w, action);
            self.area = host::spawn_area(w, self.host, &name, &aeo, phase);
            calls.push(format!("area {} {}", aeo, self.area));
        }
        if self.charging {
            self.charging_end(w, holder, serial, calls);
            return;
        }
        if host::state(w, self.host) == grid_entity_state::DEPLOYING {
            host::cut_deploy(w, self.host);
            calls.push("deploy_cut".to_string());
        }
        if !host::has_targeting(w, self.host) {
            self.end(w, holder, serial, calls);
            calls.push("finish no_component".to_string());
            return;
        }
        // The point is carried ahead before the clamp, and kept as it was carried.
        self.y += host::team_sign(w, self.host) * self.columns().target_radius;
        let clamped = host::clamp(w, self.host, self.x, self.y);
        self.x = clamped[0];
        self.y = clamped[1];
        calls.push(format!("charge {} {}", self.x, self.y));
        host::charge(w, self.host, self.x, self.y);
        self.charging = true;
    }

    pub fn charging_end(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32, calls: &mut Vec<String>) {
        if host::state(w, self.host) != grid_entity_state::DASHING {
            self.end(w, holder, serial, calls);
            calls.push("finish charge_over".to_string());
        }
    }

    pub fn end(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32, calls: &mut Vec<String>) {
        ai::finish_base(w, holder, serial);
        if self.area >= 0 {
            host::end_area(w, self.host, self.area);
            calls.push(format!("area_end {}", self.area));
        }
    }
}
