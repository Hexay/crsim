//! Units: targeting holds, abilities, pushback, relocation, hiding, activation, chains.

use crate::battle::unit::activation_event::ActivationEvent;
use crate::battle::unit::world_observer::EventValue;
use crate::pathfinding::combat::area_damage::Area;

use super::WorldEvents;
use super::values::*;

impl WorldEvents {
    #[allow(clippy::too_many_arguments)]
    pub fn special_armed(
        &mut self,
        tick: i32,
        unit: i32,
        reference: i32,
        distance_squared: i64,
        ring_min: i32,
        ring_max: i32,
        load_ms: i32,
        after_ms: i32,
    ) {
        let args = vec![
            r(unit),
            r(reference),
            l(distance_squared),
            i(ring_min),
            i(ring_max),
            i(load_ms),
            i(after_ms),
        ];
        self.record("specialArmed", tick, args);
    }

    pub fn hold_left(&mut self, tick: i32, unit: i32, projectile: i32) {
        self.record("holdLeft", tick, vec![r(unit), r(projectile)]);
    }

    pub fn follow_left(&mut self, tick: i32, unit: i32, projectile: i32) {
        self.record("followLeft", tick, vec![r(unit), r(projectile)]);
    }

    pub fn reflected(&mut self, tick: i32, reflection: EventValue) {
        self.record("reflected", tick, vec![reflection]);
    }

    pub fn character_played(&mut self, tick: i32, unit: i32) {
        self.record("characterPlayed", tick, vec![r(unit)]);
    }

    pub fn ability_requested(&mut self, tick: i32, unit: i32, now: bool) {
        self.record("abilityRequested", tick, vec![r(unit), b(now)]);
    }

    pub fn ability_fired(&mut self, tick: i32, unit: i32) {
        self.record("abilityFired", tick, vec![r(unit)]);
    }

    pub fn kamikaze_hit_ended(&mut self, tick: i32, unit: i32, kills: bool) {
        self.record("kamikazeHitEnded", tick, vec![r(unit), b(kills)]);
    }

    pub fn pushback_requested(
        &mut self,
        tick: i32,
        unit: i32,
        started: bool,
        from_x: i32,
        from_y: i32,
        pushback: EventValue,
    ) {
        let args = vec![r(unit), b(started), i(from_x), i(from_y), pushback];
        self.record("pushbackRequested", tick, args);
    }

    pub fn relocated(&mut self, tick: i32, unit: i32, x: i32, y: i32, to_x: i32, to_y: i32) {
        self.record(
            "relocated",
            tick,
            vec![r(unit), i(x), i(y), i(to_x), i(to_y)],
        );
    }

    pub fn area_damaged(&mut self, tick: i32, owner: i32, area: &Area, outcome: EventValue) {
        self.record(
            "areaDamaged",
            tick,
            vec![r(owner), damage_area(area), outcome],
        );
    }

    /// The observer hears `collector.side()`; the caller passes it as `side`.
    pub fn elixir_collected(&mut self, tick: i32, collector: i32, side: i32, amount: i32) {
        self.shown_gains[(side & 1) as usize] += amount * crate::battle::r#match::match_side::MatchSide::SCALE;
        self.record(
            "elixirCollected",
            tick,
            vec![r(collector), i(side), i(amount)],
        );
    }

    pub fn deploy_end_visited(&mut self, tick: i32, unit: i32) {
        self.record("deployEndVisited", tick, vec![r(unit)]);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn hide_visited(
        &mut self,
        tick: i32,
        unit: i32,
        state: i32,
        before: i32,
        after: i32,
        step: i32,
        effects: &[String],
    ) {
        let args = vec![
            r(unit),
            i(state),
            i(before),
            i(after),
            i(step),
            strs(effects),
        ];
        self.record("hideVisited", tick, args);
    }

    pub fn hiding_hook_scheduled(&mut self, tick: i32, unit: i32, column: &str, action: &str) {
        self.record(
            "hidingHookScheduled",
            tick,
            vec![r(unit), s(column), s(action)],
        );
    }

    pub fn activation(&mut self, tick: i32, king_id: i32, event: &ActivationEvent) {
        self.record("activation", tick, vec![r(king_id), event.value()]);
    }

    pub fn chain_linked(&mut self, tick: i32, unit: i32, after: Option<i32>) {
        self.record("chainLinked", tick, vec![r(unit), or(after)]);
    }

    pub fn chain_unlinked(&mut self, tick: i32, unit: i32) {
        self.record("chainUnlinked", tick, vec![r(unit)]);
    }
}
