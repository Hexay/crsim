//! Goblinstein runs and the champion slots.

use crate::battle::unit::world_observer::EventValue;

use super::WorldEvents;
use super::values::*;

impl WorldEvents {
    pub fn goblinstein_started(&mut self, tick: i32, owner: i32, action: &str, phase: i32) {
        self.record(
            "goblinsteinStarted",
            tick,
            vec![r(owner), s(action), i(phase)],
        );
    }

    pub fn goblinstein_connected(&mut self, tick: i32, owner: i32, connected: Option<i32>) {
        self.record("goblinsteinConnected", tick, vec![r(owner), or(connected)]);
    }

    pub fn goblinstein_death_area_made(
        &mut self,
        tick: i32,
        owner: i32,
        left: i32,
        death_area: i32,
        x: i32,
        y: i32,
    ) {
        let args = vec![r(owner), r(left), r(death_area), i(x), i(y)];
        self.record("goblinsteinDeathAreaMade", tick, args);
    }

    pub fn goblinstein_death_area_ended(&mut self, tick: i32, owner: i32, death_area: i32) {
        self.record(
            "goblinsteinDeathAreaEnded",
            tick,
            vec![r(owner), r(death_area)],
        );
    }

    pub fn goblinstein_stepped(&mut self, tick: i32, owner: i32, step: &str) {
        self.record("goblinsteinStepped", tick, vec![r(owner), s(step)]);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn tether_damage_pass(
        &mut self,
        tick: i32,
        owner: i32,
        ax: i32,
        ay: i32,
        bx: i32,
        by: i32,
        found: Option<&[i32]>,
    ) {
        let args = vec![r(owner), i(ax), i(ay), i(bx), i(by), orefs(found)];
        self.record("tetherDamagePass", tick, args);
    }

    pub fn champion_stepped(
        &mut self,
        tick: i32,
        slot: EventValue,
        elixir: i32,
        views: EventValue,
    ) {
        self.record("championStepped", tick, vec![slot, i(elixir), views]);
    }

    pub fn champion_deck_pass(&mut self, tick: i32, slot: EventValue) {
        self.record("championDeckPass", tick, vec![slot]);
    }

    pub fn champion_followed(&mut self, tick: i32, slot: EventValue, play: &str) {
        self.record("championFollowed", tick, vec![slot, s(play)]);
    }

    pub fn champion_activated(&mut self, tick: i32, slot: EventValue, requested: &[i32]) {
        self.record("championActivated", tick, vec![slot, refs(requested)]);
    }

    pub fn champion_cooldown_out(&mut self, tick: i32, slot: EventValue) {
        self.record("championCooldownOut", tick, vec![slot]);
    }
}
