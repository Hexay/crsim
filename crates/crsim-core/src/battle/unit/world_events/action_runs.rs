//! Uppercut, knockback and resetable area effect runs, shape lists.

use super::WorldEvents;
use super::values::*;

impl WorldEvents {
    #[allow(clippy::too_many_arguments)]
    pub fn uppercut_started(
        &mut self,
        tick: i32,
        unit: i32,
        action: &str,
        phase: i32,
        instigator: Option<i32>,
        target: i32,
        finished: bool,
    ) {
        let args = vec![
            r(unit),
            s(action),
            i(phase),
            or(instigator),
            r(target),
            b(finished),
        ];
        self.record("uppercutStarted", tick, args);
    }

    pub fn uppercut_stepped(
        &mut self,
        tick: i32,
        unit: i32,
        delay: i32,
        finished: bool,
        outcome: &str,
        push_point: Option<&[i32]>,
    ) {
        let args = vec![r(unit), i(delay), b(finished), s(outcome), oints(push_point)];
        self.record("uppercutStepped", tick, args);
    }

    /// The observer also hears `unit.currentTarget()`: the caller passes `current`.
    pub fn uppercut_marked(
        &mut self,
        tick: i32,
        unit: i32,
        target: i32,
        priority: i32,
        current: Option<i32>,
    ) {
        self.record(
            "uppercutMarked",
            tick,
            vec![r(unit), r(target), i(priority), or(current)],
        );
    }

    pub fn target_queue_flushed(&mut self, tick: i32, unit: i32) {
        self.record("targetQueueFlushed", tick, vec![r(unit)]);
    }

    pub fn uppercut_target_left(&mut self, tick: i32, unit: i32, target: i32) {
        self.record("uppercutTargetLeft", tick, vec![r(unit), r(target)]);
    }

    pub fn knockback_started(
        &mut self,
        tick: i32,
        unit: i32,
        action: &str,
        phase: i32,
        instigator: Option<i32>,
        counter: i32,
    ) {
        let args = vec![r(unit), s(action), i(phase), or(instigator), i(counter)];
        self.record("knockbackStarted", tick, args);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn knockback_stepped(
        &mut self,
        tick: i32,
        unit: i32,
        before: i32,
        after: i32,
        height: i32,
        tags: i64,
        finished: bool,
    ) {
        let args = vec![
            r(unit),
            i(before),
            i(after),
            i(height),
            l(tags),
            b(finished),
        ];
        self.record("knockbackStepped", tick, args);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn resetable_started(
        &mut self,
        tick: i32,
        unit: i32,
        phase: i32,
        instigator: Option<i32>,
        area_effect: i32,
        x: i32,
        y: i32,
    ) {
        let args = vec![r(unit), i(phase), or(instigator), r(area_effect), i(x), i(y)];
        self.record("resetableStarted", tick, args);
    }

    pub fn resetable_ended(&mut self, tick: i32, unit: i32, area_effect: &str) {
        self.record("resetableEnded", tick, vec![r(unit), s(area_effect)]);
    }

    pub fn resetable_retriggered(
        &mut self,
        tick: i32,
        unit: i32,
        phase: i32,
        area_effect: &str,
        countdown: Option<i32>,
    ) {
        let args = vec![r(unit), i(phase), s(area_effect), oi(countdown)];
        self.record("resetableRetriggered", tick, args);
    }

    pub fn resetable_left(&mut self, tick: i32, unit: i32, area_effect: &str) {
        self.record("resetableLeft", tick, vec![r(unit), s(area_effect)]);
    }

    pub fn resetable_released(
        &mut self,
        tick: i32,
        unit: i32,
        area_effect: &str,
        before: i32,
        after: i32,
    ) {
        self.record(
            "resetableReleased",
            tick,
            vec![r(unit), s(area_effect), i(before), i(after)],
        );
    }

    pub fn shape_listed(&mut self, tick: i32, area_effect: i32, listed: &[i32]) {
        self.record("shapeListed", tick, vec![r(area_effect), refs(listed)]);
    }
}
