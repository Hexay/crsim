//! Projectile runs: swaps, deflection, executioner, rolling, capture.

use super::WorldEvents;
use super::values::*;

impl WorldEvents {
    pub fn projectile_starting(&mut self, tick: i32, projectile: i32, action: &str) {
        self.record("projectileStarting", tick, vec![r(projectile), s(action)]);
    }

    pub fn projectile_swapped(&mut self, tick: i32, projectile: i32, from: &str, to: &str) {
        self.record(
            "projectileSwapped",
            tick,
            vec![r(projectile), s(from), s(to)],
        );
    }

    pub fn projectile_self_deflected(
        &mut self,
        tick: i32,
        projectile: i32,
        action: &str,
        deflector: i32,
    ) {
        self.record(
            "projectileSelfDeflected",
            tick,
            vec![r(projectile), s(action), r(deflector)],
        );
    }

    pub fn executioner_started(&mut self, tick: i32, axe: i32, action: &str, phase: i32) {
        self.record(
            "executionerStarted",
            tick,
            vec![r(axe), s(action), i(phase)],
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn axe_damage(
        &mut self,
        tick: i32,
        axe: i32,
        target: Option<i32>,
        hit_id: i32,
        before: i32,
        after: i32,
        edge: Option<i32>,
        strong: bool,
    ) {
        let args = vec![
            r(axe),
            or(target),
            i(hit_id),
            i(before),
            i(after),
            oi(edge),
            b(strong),
        ];
        self.record("axeDamage", tick, args);
    }

    pub fn axe_hit_action(&mut self, tick: i32, axe: i32, target: i32, action: &str, hit_id: i32) {
        self.record(
            "axeHitAction",
            tick,
            vec![r(axe), r(target), s(action), i(hit_id)],
        );
    }

    pub fn roll_started(
        &mut self,
        tick: i32,
        projectile: i32,
        action: &str,
        phase: i32,
        destination_x: i32,
        destination_y: i32,
    ) {
        let args = vec![
            r(projectile),
            s(action),
            i(phase),
            i(destination_x),
            i(destination_y),
        ];
        self.record("rollStarted", tick, args);
    }

    pub fn capture_started(&mut self, tick: i32, owner: i32, action: &str, phase: i32) {
        self.record("captureStarted", tick, vec![r(owner), s(action), i(phase)]);
    }

    pub fn rolled(&mut self, tick: i32, projectile: i32, released: bool) {
        self.record("rolled", tick, vec![r(projectile), b(released)]);
    }

    pub fn capture_requested(
        &mut self,
        tick: i32,
        owner: i32,
        unit: i32,
        priority: i32,
        answer: bool,
    ) {
        self.record(
            "captureRequested",
            tick,
            vec![r(owner), r(unit), i(priority), b(answer)],
        );
    }

    pub fn capture_scheduled(&mut self, tick: i32, owner: i32, cause: i32, action: &str) {
        self.record(
            "captureScheduled",
            tick,
            vec![r(owner), r(cause), s(action)],
        );
    }

    pub fn capture_tags_folded(&mut self, tick: i32, unit: i32, hidden: bool, word: i64) {
        self.record("captureTagsFolded", tick, vec![r(unit), b(hidden), l(word)]);
    }

    pub fn capture_stepped(
        &mut self,
        tick: i32,
        owner: i32,
        captured: &[i32],
        complete: &[i32],
        times_ms: &[i32],
    ) {
        let args = vec![r(owner), ints(captured), ints(complete), ints(times_ms)];
        self.record("captureStepped", tick, args);
    }
}
