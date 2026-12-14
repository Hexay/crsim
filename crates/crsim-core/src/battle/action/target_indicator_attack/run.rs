//! A target indicator attack's run: the load and cooldown clocks, the attacks under way with
//! their signals and projectiles, the ring finder and the step and stop reports.

use super::{
    NONE, STEP_MS, TargetIndicatorAttackColumns as Columns, TargetIndicatorAttackEvent as Event,
    TargetIndicatorAttackFields as Fields,
};
use crate::battle::action::action_instance as ai;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::battle_action::Action;
use crate::battle::action::target_indicator_host as host;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::math::fixed_math;

/// The run's enclosing `TargetIndicatorAttack` and its columns.
fn attack_of(w: &mut BattleWorld, holder: EntityRef, serial: u32) -> (ActionRef, Columns) {
    let me = ai::action(w, holder, serial);
    let tree = w.tree(me.tree);
    match tree.get(tree.resolve(me.id)) {
        Action::TargetIndicatorAttack(a) => (me, a.columns.clone()),
        _ => unreachable!("a TargetIndicatorAttack run of another action"),
    }
}

/// `TargetIndicatorAttack.Run`; `host` is the owner (its TargetIndicatorHost).
#[derive(Clone, Debug, Default)]
pub struct TargetIndicatorAttackRun {
    pub host: EntityRef,
    pub load_ms: i32,
    pub cooldown_ms: i32,
    pub times_ms: Vec<i32>,
    pub signals: Vec<i32>,
    pub projectiles: Vec<i32>,
    pub finished: Vec<i32>,
    pub cached: bool,
    pub target: i32,
    pub calls: Vec<String>,
}

impl TargetIndicatorAttackRun {
    pub fn new(host: EntityRef) -> Self {
        TargetIndicatorAttackRun { host, cooldown_ms: -1, target: NONE, ..Default::default() }
    }

    pub fn fields(&self, w: &mut BattleWorld, holder: EntityRef, serial: u32) -> Fields {
        let (_, columns) = attack_of(w, holder, serial);
        let tags = ai::listed(w, holder, serial).tags;
        Fields {
            load_ms: self.load_ms,
            cooldown_ms: self.cooldown_ms,
            times_ms: self.times_ms.clone(),
            signals: self.signals.clone(),
            projectiles: self.projectiles.clone(),
            stop_tags: columns.stop_tags != 0 && (tags & columns.stop_tags) == columns.stop_tags,
        }
    }

    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let before = self.fields(w, holder, serial);
        self.calls.clear();
        self.step(w, holder, serial);
        // A step that only asked the finder for nobody, or ended no attack, is not told.
        if self.calls.iter().any(|c| c != "find null" && c != "abort 0") {
            let after = self.fields(w, holder, serial);
            host::log(w, self.host, Event::Stepped { before, calls: self.calls.clone(), after });
        }
    }

    pub fn step(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let (_, columns) = attack_of(w, holder, serial);
        self.cached = false;
        let rate = host::time_step(w, self.host, STEP_MS);
        ai::clear_tags(w, holder, serial, columns.stop_tags);
        if host::active(w, self.host) {
            self.load_ms += rate;
        }
        if host::no_attack(w, self.host) || !host::active(w, self.host) {
            self.calls.push(format!("abort {}", self.times_ms.len()));
            self.end_attacks(w, holder, serial);
            if self.cooldown_ms >= 0 {
                self.cooldown_ms = 0;
            }
            return;
        }
        if self.load_ms <= columns.load_time_ms {
            return;
        }
        if self.times_ms.is_empty()
            && (self.cooldown_ms < 0 || self.cooldown_ms >= columns.attack_cooldown_ms)
        {
            if self.find(w, holder, serial) != NONE {
                self.times_ms.push(0);
                self.signals.push(NONE);
                self.projectiles.push(NONE);
                self.calls.push("begin".to_owned());
            } else {
                self.cooldown_ms = -1;
            }
        }
        // The count is read again each round.
        let mut i = 0;
        while i < self.times_ms.len() {
            self.attack(w, holder, serial, i as i32);
            i += 1;
        }
        let finished = std::mem::take(&mut self.finished);
        for &j in finished.iter().rev() {
            self.remove(w, holder, serial, j);
        }
        for t in &mut self.times_ms {
            *t += rate;
        }
        if self.cooldown_ms >= 0 {
            self.cooldown_ms += rate;
        }
    }

    pub fn attack(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32, i: i32) {
        let (me, columns) = attack_of(w, holder, serial);
        let at = i as usize;
        let signal = self.signals[at];
        let projectile = self.projectiles[at];
        let signal_live = signal != NONE && host::live(w, self.host, signal);
        let gone = projectile == NONE || !host::live(w, self.host, projectile);
        if !signal_live {
            let found = self.find(w, holder, serial);
            if found == NONE {
                self.finished.push(i);
                self.calls.push(format!("finished {i} no target"));
                return;
            }
            // The indication delay is 0, so the signal is made on the finder's step.
            let made = host::signal(w, self.host, &columns.target_aoe, found);
            self.calls.push(format!("signal {i} {found} {made}"));
            if let Some(indication) = columns.target_start_indication_action {
                host::schedule(w, self.host, me.sibling(indication), made);
            }
            self.signals[at] = made;
            return;
        }
        if !gone {
            return;
        }
        let t = self.times_ms[at];
        if t < columns.attack_delay_ms {
            return;
        }
        if t >= columns.attack_delay_ms + STEP_MS {
            self.finished.push(i);
            self.calls.push(format!("finished {i} done"));
            return;
        }
        let mut look = host::facing(w, self.host);
        fixed_math::normalize(&mut look, columns.look_offset);
        let x = look[0] + host::owner_x(w, self.host);
        let y = look[1] + host::owner_y(w, self.host);
        let launched = host::launch(w, self.host, &columns.projectile, signal, x, y, columns.projectile_start_z);
        self.calls.push(format!(
            "shoot {} {} {} {} {} {}",
            i, signal, launched, x, y, columns.projectile_start_z
        ));
        self.projectiles[at] = launched;
        self.cooldown_ms = 0;
        ai::add_tags(w, holder, serial, columns.stop_tags);
        if let Some(shoot) = columns.on_projectile_shoot_action {
            host::schedule(w, self.host, me.sibling(shoot), launched);
        }
    }

    pub fn find(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) -> i32 {
        if self.cached {
            return self.target;
        }
        self.target = self.ring_find(w, holder, serial);
        self.cached = true;
        let shown = if self.target == NONE { "null".to_owned() } else { self.target.to_string() };
        self.calls.push(format!("find {shown}"));
        self.target
    }

    pub fn ring_find(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) -> i32 {
        let (_, columns) = attack_of(w, holder, serial);
        let x = host::owner_x(w, self.host);
        let y = host::owner_y(w, self.host);
        let outer = columns.range + host::owner_radius(w, self.host);
        let inner = columns.minimum_range + host::owner_radius(w, self.host);
        let listed = host::query(w, self.host, outer, &columns.target_filter);
        let mut best = NONE;
        let mut best_distance = i32::MAX;
        for &id in &listed {
            if !self.in_ring(w, id, x, y, inner) {
                continue;
            }
            let mut d = fixed_math::squared_distance(host::x(w, self.host, id), host::y(w, self.host, id), x, y)
                - host::priority(w, self.host, id);
            d = d.max(0);
            if d < best_distance {
                best = id;
                best_distance = d;
            }
        }
        if best != NONE {
            host::log(w, self.host, Event::Found { listed, found: best });
        }
        best
    }

    pub fn in_ring(&self, w: &BattleWorld, id: i32, x: i32, y: i32, inner: i32) -> bool {
        if inner < 1 {
            // The flag is or-ed into the outer test then: every listed object is kept.
            return true;
        }
        let r = host::radius(w, self.host, id);
        let near = (r + inner) * (r + inner);
        let d = fixed_math::squared_distance(x, y, host::x(w, self.host, id), host::y(w, self.host, id));
        d >= near
    }

    pub fn end_attacks(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let (_, columns) = attack_of(w, holder, serial);
        ai::add_tags(w, holder, serial, columns.stop_tags);
        for j in (0..self.times_ms.len()).rev() {
            self.remove(w, holder, serial, j as i32);
        }
    }

    pub fn remove(&mut self, w: &mut BattleWorld, _holder: EntityRef, _serial: u32, j: i32) {
        let at = j as usize;
        self.times_ms.remove(at);
        let signal = self.signals.remove(at);
        if signal != NONE && host::live(w, self.host, signal) {
            host::end_signal(w, self.host, signal);
        }
        self.projectiles.remove(at);
        self.calls.push(format!("remove {j} {signal}"));
    }

    pub fn stop(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        self.calls.clear();
        self.calls.push(format!("stop {}", self.times_ms.len()));
        self.end_attacks(w, holder, serial);
        let after = self.fields(w, holder, serial);
        host::log(w, self.host, Event::Stopped { calls: self.calls.clone(), after });
    }
}
