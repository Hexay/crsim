//! CaptureCharacter's run, held by an ActionInstance as `Run::CaptureRun`.
//! Split: capture_run/schedules.rs holds the schedules.

mod schedules;

pub use schedules::*;

use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::battle_action::Action;
use crate::battle::action::capture_character::Columns;
use crate::battle::projectile::capture_host;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::math::fixed_math;

pub const STEP_MS: i32 = 50;
pub const CHANNEL: i32 = 0;
pub const CAPTURE_BUFF_MS: i32 = 99999;

#[derive(Clone, Debug)]
pub struct CaptureRun {
    pub columns: Columns,
    pub host: EntityRef,
    pub captured: Vec<i32>,
    pub times_ms: Vec<i32>,
    pub lengths: Vec<i32>,
    pub complete: Vec<i32>,
    pub claimed: Vec<i32>,
    pub first_captured: bool,
    pub hit_timer_ms: i32,
    pub cooldown_ms: i32,
}

impl CaptureRun {
    pub fn new(w: &mut BattleWorld, row: ActionRef, host: EntityRef) -> Self {
        let columns = match w.tree(row.tree).get(row.id) {
            Action::CaptureCharacter(a) => a.columns.clone(),
            _ => panic!("a CaptureRun runs a CaptureCharacter"),
        };
        CaptureRun {
            columns,
            host,
            captured: Vec::new(),
            times_ms: Vec::new(),
            lengths: Vec::new(),
            complete: Vec::new(),
            claimed: Vec::new(),
            first_captured: false,
            hit_timer_ms: 0,
            cooldown_ms: 0,
        }
    }

    pub fn captured(&self) -> Vec<i32> {
        self.captured.clone()
    }

    pub fn complete(&self) -> Vec<i32> {
        self.complete.clone()
    }

    pub fn times_ms(&self) -> Vec<i32> {
        self.times_ms.clone()
    }

    pub fn update(&mut self, w: &mut BattleWorld, _holder: EntityRef, _serial: u32) {
        // The captures that have left the battle or died, from the last: each starts the cooldown.
        for k in (0..self.captured.len()).rev() {
            if !w.listed_and_alive(self.captured[k]) {
                let id = self.captured.remove(k);
                self.times_ms.remove(k);
                self.cooldown_ms = self.columns.capture_cooldown_ms;
                if let Some(at) = self.complete.iter().position(|c| *c == id) {
                    self.complete.remove(at);
                }
            }
        }
        if capture_host::claims(w, self.host) {
            claims(w, self);
        }
        drags(w, self);
        if self.cooldown_ms >= 1 {
            self.cooldown_ms -= STEP_MS;
        }
        let (tick, owner) = (w.tick(), capture_host::owner(w, self.host));
        let owner = w.base_id(owner);
        w.events
            .capture_stepped(tick, owner, &self.captured, &self.complete, &self.times_ms);
    }
}

pub fn claims(w: &mut BattleWorld, run: &mut CaptureRun) {
    let x = capture_host::x(w, run.host);
    let y = capture_host::y(w, run.host);
    w.locks();
    // Last step's claims, from the last: each whose lock the owner holds and that passes the
    // filter is captured at the pull centre; then every claim is forgotten.
    let centre_x = x + run.columns.pull_center_offset_x;
    let centre_y = y + run.columns.pull_center_offset_y;
    for k in (0..run.claimed.len()).rev() {
        let id = run.claimed[k];
        let host_id = capture_host::id(w, run.host);
        let held = w.locks.as_ref().expect("made above").claim(host_id, id, CHANNEL);
        if !held {
            continue;
        }
        let filter = run.columns.target_filter.clone();
        if let Some(unit) = w.live_entity(id)
            && capture_host::passes(w, run.host, unit, &filter)
        {
            capture(w, run, unit, centre_x, centre_y);
        }
    }
    run.claimed.clear();
    if (run.captured.len() as i32) < run.columns.number_of_units_to_capture && run.cooldown_ms <= 0
    {
        let filter = run.columns.target_filter.clone();
        let mut found = capture_host::query(w, run.host, run.columns.capture_radius, &filter);
        while !found.is_empty()
            && ((run.captured.len() + run.claimed.len()) as i32)
                < run.columns.number_of_units_to_capture
        {
            let pick = nearest(w, &found, x, y).expect("a nearest of a non-empty list");
            let at = found.iter().position(|f| *f == pick).expect("picked from the list");
            found.remove(at);
            let pick_id = w.base_id(pick);
            if run.captured.contains(&pick_id) {
                continue;
            }
            let view = &w.we(pick).view;
            let priority = (run.columns.capture_priority.wrapping_shl(16))
                - fixed_math::guarded_distance(x - view.x, y - view.y);
            let host_id = capture_host::id(w, run.host);
            let answer = w.locks().request(host_id, pick_id, CHANNEL, priority, 0);
            let (tick, owner) = (w.tick(), capture_host::owner(w, run.host));
            let owner = w.base_id(owner);
            w.events.capture_requested(tick, owner, pick_id, priority, answer);
            run.claimed.push(pick_id);
        }
    }
}

pub fn drags(w: &mut BattleWorld, run: &mut CaptureRun) {
    if run.captured.is_empty() {
        run.hit_timer_ms = 0;
        return;
    }
    let timer = run.hit_timer_ms;
    if timer >= run.columns.hit_frequency_ms {
        run.hit_timer_ms = 0;
    }
    let mut reached = false;
    for k in 0..run.captured.len() {
        let unit = w.live_entity(run.captured[k]).expect("a capture alive after the sweep");
        let t = run.times_ms[k];
        let delayed = t >= run.columns.drag_delay_ms;
        if delayed
            && drag(w, run, unit, t - run.columns.drag_delay_ms, run.lengths[k])
            && let Some(hide) = run.columns.hide_action.clone()
            && !w.tagged_hidden(unit)
        {
            schedule_on_unit(w, run, unit, &hide);
        }
        run.times_ms[k] = t + STEP_MS;
        if timer >= run.columns.hit_frequency_ms {
            capture_host::hit(w, run.host, unit, run.columns.damage_per_hit);
        }
        reached |= delayed;
    }
    // The timer runs while a capture has reached its drag, at the owner's hit speed.
    run.hit_timer_ms = if reached {
        run.hit_timer_ms + capture_host::hit_step(w, run.host, STEP_MS)
    } else {
        0
    };
}

pub fn capture(w: &mut BattleWorld, run: &mut CaptureRun, unit: EntityRef, x: i32, y: i32) {
    let (ux, uy) = (w.we(unit).view.x, w.we(unit).view.y);
    run.captured.push(w.base_id(unit));
    run.times_ms.push(0);
    run.lengths.push(fixed_math::guarded_distance(x - ux, y - uy));
    if !run.first_captured {
        run.first_captured = true;
        if let Some(action) = run.columns.on_first_capture_action.clone() {
            schedule_on_owner(w, run, unit, &action);
        }
    }
    if let Some(action) = run.columns.action_on_captured_object.clone() {
        schedule_on_unit(w, run, unit, &action);
    }
    if let Some(buff) = run.columns.buff_during_capture.clone() {
        capture_host::buff(w, run.host, unit, &buff, CAPTURE_BUFF_MS);
    }
}

pub fn drag(
    w: &mut BattleWorld,
    run: &mut CaptureRun,
    unit: EntityRef,
    t: i32,
    length: i32,
) -> bool {
    w.capture_tagged(unit, run.columns.buff_during_capture.is_none());
    let x = capture_host::x(w, run.host);
    let y = capture_host::y(w, run.host);
    let (ax, ay) = (w.we(unit).view.x, w.we(unit).view.y);
    let distance = fixed_math::guarded_distance(x - ax, y - ay);
    let paused = t - run.columns.time_paused_when_grabbing_ms;
    if paused < 0 {
        let name = capture_host::name(w, run.host);
        w.capture_faced(&name, unit, x, y);
        return false;
    }
    let drag_time = run.columns.capture_drag_time_ms;
    if paused >= drag_time || distance < run.columns.hide_distance {
        capture_host::has_capture(w, run.host);
        let name = capture_host::name(w, run.host);
        let (modifier, cap) = (run.columns.height_modifier, run.columns.height_modifier_cap);
        w.capture_put_on(&name, unit, x, y, modifier, cap);
        let id = w.base_id(unit);
        if !run.complete.contains(&id) {
            run.complete.push(id);
            if let Some(action) = run.columns.on_capture_action.clone() {
                schedule_on_owner(w, run, unit, &action);
            }
        }
        return true;
    }
    // An eased share: the sine of the drag's share of a quarter turn, in whole degrees.
    let angle = paused.wrapping_mul(100000) / drag_time * 90 / 100000;
    let sine = fixed_math::sine1024(angle);
    let step = (length - run.columns.hide_distance)
        .wrapping_mul(sine)
        .wrapping_mul(50)
        / 1048
        / drag_time;
    let mut vec = [x - ax, y - ay];
    fixed_math::normalize(&mut vec, step);
    let name = capture_host::name(w, run.host);
    w.capture_dragged(&name, unit, ax + vec[0], ay + vec[1], x, y);
    false
}
