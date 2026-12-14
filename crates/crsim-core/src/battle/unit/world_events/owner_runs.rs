//! Team filters, instigators, alive timers, souls, lanes, berserk, Goblin Hut.

use crate::battle::unit::world_observer::EventValue;

use super::WorldEvents;
use super::values::*;

impl WorldEvents {
    pub fn filtered_by_team(
        &mut self,
        tick: i32,
        unit: i32,
        action: &str,
        instigator: Option<i32>,
        same_team: bool,
        chosen: Option<&str>,
    ) {
        let args = vec![r(unit), s(action), or(instigator), b(same_team), os(chosen)];
        self.record("filteredByTeam", tick, args);
    }

    pub fn instigator_gone(&mut self, tick: i32, unit: i32, action: &str, scheduled: &str) {
        self.record(
            "instigatorGone",
            tick,
            vec![r(unit), s(action), s(scheduled)],
        );
    }

    pub fn alive_timer_fired(&mut self, tick: i32, area_effect: i32, action: &str) {
        self.record("aliveTimerFired", tick, vec![r(area_effect), s(action)]);
    }

    pub fn souls_spent(
        &mut self,
        tick: i32,
        unit: i32,
        area_effect: i32,
        souls: i32,
        count: i32,
        lifetime_ms: i32,
    ) {
        let args = vec![r(unit), r(area_effect), i(souls), i(count), i(lifetime_ms)];
        self.record("soulsSpent", tick, args);
    }

    pub fn ability_state_entered(&mut self, tick: i32, unit: i32, countdown: i32) {
        self.record("abilityStateEntered", tick, vec![r(unit), i(countdown)]);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn lanes_switched(
        &mut self,
        tick: i32,
        unit: i32,
        mirrored_x: i32,
        mirrored_y: i32,
        to_x: i32,
        to_y: i32,
        reference: Option<i32>,
    ) {
        let args = vec![
            r(unit),
            i(mirrored_x),
            i(mirrored_y),
            i(to_x),
            i(to_y),
            or(reference),
        ];
        self.record("lanesSwitched", tick, args);
    }

    pub fn instigator_checked(
        &mut self,
        tick: i32,
        owner: i32,
        action: &str,
        instigator: Option<i32>,
        scheduled: Option<&str>,
    ) {
        let args = vec![r(owner), s(action), or(instigator), os(scheduled)];
        self.record("instigatorChecked", tick, args);
    }

    pub fn berserked(&mut self, tick: i32, unit: i32, event: EventValue, before: i32, index: i32) {
        self.record("berserked", tick, vec![r(unit), event, i(before), i(index)]);
    }

    pub fn goblin_hut_logged(&mut self, tick: i32, hut: i32, event: EventValue) {
        self.record("goblinHutLogged", tick, vec![r(hut), event]);
    }
}
