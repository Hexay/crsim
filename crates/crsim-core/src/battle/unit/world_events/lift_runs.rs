//! Air-to-ground and ground-to-air runs, laser, life time end, on-hit actions.

use crate::battle::unit::world_observer::EventValue;

use super::WorldEvents;
use super::values::*;

impl WorldEvents {
    #[allow(clippy::too_many_arguments)]
    pub fn air_to_ground_started(
        &mut self,
        tick: i32,
        unit: i32,
        action: &str,
        phase: i32,
        phase_now: i32,
        counter: i32,
        height: i32,
    ) {
        let args = vec![
            r(unit),
            s(action),
            i(phase),
            i(phase_now),
            i(counter),
            i(height),
        ];
        self.record("airToGroundStarted", tick, args);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn air_to_ground_stepped(
        &mut self,
        tick: i32,
        unit: i32,
        phase_before: i32,
        phase_after: i32,
        counter_before: i32,
        counter_after: i32,
        done: bool,
        pushes: &[i32],
    ) {
        let args = vec![
            r(unit),
            i(phase_before),
            i(phase_after),
            i(counter_before),
            i(counter_after),
            b(done),
            ints(pushes),
        ];
        self.record("airToGroundStepped", tick, args);
    }

    pub fn air_to_ground_retriggered(
        &mut self,
        tick: i32,
        unit: i32,
        action: &str,
        phase: i32,
        counter: i32,
    ) {
        self.record(
            "airToGroundRetriggered",
            tick,
            vec![r(unit), s(action), i(phase), i(counter)],
        );
    }

    pub fn ground_to_air_started(
        &mut self,
        tick: i32,
        unit: i32,
        action: &str,
        phase: i32,
        phase_now: i32,
        counter: i32,
    ) {
        let args = vec![r(unit), s(action), i(phase), i(phase_now), i(counter)];
        self.record("groundToAirStarted", tick, args);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn ground_to_air_stepped(
        &mut self,
        tick: i32,
        unit: i32,
        phase_before: i32,
        phase_after: i32,
        counter_before: i32,
        counter_after: i32,
        pushes: &[i32],
    ) {
        let args = vec![
            r(unit),
            i(phase_before),
            i(phase_after),
            i(counter_before),
            i(counter_after),
            ints(pushes),
        ];
        self.record("groundToAirStepped", tick, args);
    }

    pub fn laser_started(
        &mut self,
        tick: i32,
        area_effect: i32,
        action: &str,
        phase: i32,
        timer_ms: i32,
    ) {
        self.record(
            "laserStarted",
            tick,
            vec![r(area_effect), s(action), i(phase), i(timer_ms)],
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn laser_fired(
        &mut self,
        tick: i32,
        area_effect: i32,
        count: i32,
        index: i32,
        targets: &[i32],
        action: Option<&str>,
        timer_before: i32,
        timer_after: i32,
    ) {
        let args = vec![
            r(area_effect),
            i(count),
            i(index),
            refs(targets),
            os(action),
            i(timer_before),
            i(timer_after),
        ];
        self.record("laserFired", tick, args);
    }

    pub fn life_time_end_scheduled(&mut self, tick: i32, area_effect: i32, action: &str) {
        self.record(
            "lifeTimeEndScheduled",
            tick,
            vec![r(area_effect), s(action)],
        );
    }

    pub fn on_hit_action_scheduled(
        &mut self,
        tick: i32,
        area_effect: i32,
        target: i32,
        action: EventValue,
    ) {
        self.record(
            "onHitActionScheduled",
            tick,
            vec![r(area_effect), r(target), action],
        );
    }
}
