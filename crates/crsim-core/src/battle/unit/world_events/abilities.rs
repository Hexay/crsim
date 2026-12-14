//! Dashes, combat gates, shields, charges, spawners, guards, Boss Bandit, tags.

use crate::battle::unit::world_observer::EventValue;

use super::WorldEvents;
use super::values::*;

impl WorldEvents {
    #[allow(clippy::too_many_arguments)]
    pub fn chain_dash_started(
        &mut self,
        tick: i32,
        unit: i32,
        from_x: i32,
        from_y: i32,
        aim_x: i32,
        aim_y: i32,
        radius: i32,
    ) {
        let args = vec![r(unit), i(from_x), i(from_y), i(aim_x), i(aim_y), i(radius)];
        self.record("chainDashStarted", tick, args);
    }

    pub fn chain_dashed(&mut self, tick: i32, unit: i32, next: i32, count: i32, x: i32, y: i32) {
        self.record(
            "chainDashed",
            tick,
            vec![r(unit), r(next), i(count), i(x), i(y)],
        );
    }

    pub fn chain_dash_ended(&mut self, tick: i32, unit: i32, count: i32, reference: Option<i32>) {
        self.record(
            "chainDashEnded",
            tick,
            vec![r(unit), i(count), or(reference)],
        );
    }

    pub fn ability_buffed(
        &mut self,
        tick: i32,
        unit: i32,
        buff: &str,
        time_ms: i32,
        packed_level: i32,
    ) {
        self.record(
            "abilityBuffed",
            tick,
            vec![r(unit), s(buff), i(time_ms), i(packed_level)],
        );
    }

    pub fn group_linked(&mut self, tick: i32, source: i32, child: i32) {
        self.record("groupLinked", tick, vec![r(source), r(child)]);
    }

    pub fn destroyed_at_limit(&mut self, tick: i32, spawner: i32) {
        self.record("destroyedAtLimit", tick, vec![r(spawner)]);
    }

    pub fn combat_gate_dropped(&mut self, tick: i32, entity: i32, reference: i32, hit_speed: i32) {
        self.record(
            "combatGateDropped",
            tick,
            vec![r(entity), r(reference), i(hit_speed)],
        );
    }

    pub fn combat_component_switched(&mut self, tick: i32, entity: i32, on: bool, hit_speed: i32) {
        self.record(
            "combatComponentSwitched",
            tick,
            vec![r(entity), b(on), i(hit_speed)],
        );
    }

    pub fn shield_hit(&mut self, tick: i32, target: i32, damage: i32, before: i32, after: i32) {
        self.record(
            "shieldHit",
            tick,
            vec![r(target), i(damage), i(before), i(after)],
        );
    }

    pub fn buff_charge_reset(
        &mut self,
        tick: i32,
        unit: i32,
        instance: EventValue,
        before: i32,
        after: i32,
    ) {
        self.record(
            "buffChargeReset",
            tick,
            vec![r(unit), instance, i(before), i(after)],
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn dash_started(
        &mut self,
        tick: i32,
        unit: i32,
        reference: Option<i32>,
        from_x: i32,
        from_y: i32,
        aim_x: i32,
        aim_y: i32,
    ) {
        let args = vec![
            r(unit),
            or(reference),
            i(from_x),
            i(from_y),
            i(aim_x),
            i(aim_y),
        ];
        self.record("dashStarted", tick, args);
    }

    pub fn dash_landed(&mut self, tick: i32, unit: i32, hit: Option<i32>, damage: i32, area: bool) {
        self.record(
            "dashLanded",
            tick,
            vec![r(unit), or(hit), i(damage), b(area)],
        );
    }

    pub fn charge_completed(&mut self, tick: i32, unit: i32, progress: i32) {
        self.record("chargeCompleted", tick, vec![r(unit), i(progress)]);
    }

    pub fn charge_lost(&mut self, tick: i32, unit: i32) {
        self.record("chargeLost", tick, vec![r(unit)]);
    }

    pub fn movement_state_requested(&mut self, tick: i32, unit: i32, from: i32, to: i32) {
        self.record(
            "movementStateRequested",
            tick,
            vec![r(unit), i(from), i(to)],
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn spawner_fired(
        &mut self,
        tick: i32,
        spawner: i32,
        row: &str,
        count: i32,
        radius: i32,
        timer_after: i32,
        wave_made: i32,
    ) {
        let args = vec![
            r(spawner),
            s(row),
            i(count),
            i(radius),
            i(timer_after),
            i(wave_made),
        ];
        self.record("spawnerFired", tick, args);
    }

    pub fn soul_counted(&mut self, tick: i32, unit: i32, dying: i32, souls: i32) {
        self.record("soulCounted", tick, vec![r(unit), r(dying), i(souls)]);
    }

    /// The observer hears `action.name()`; the caller passes the name.
    pub fn guard_first_stepped(&mut self, tick: i32, area_effect: i32, action: &str) {
        self.record("guardFirstStepped", tick, vec![r(area_effect), s(action)]);
    }

    pub fn guard_stepped(
        &mut self,
        tick: i32,
        guard: i32,
        charging: bool,
        tags: i64,
        done: bool,
        calls: &[String],
    ) {
        let args = vec![r(guard), b(charging), l(tags), b(done), strs(calls)];
        self.record("guardStepped", tick, args);
    }

    /// The observer hears `action.name()`; the caller passes the name.
    #[allow(clippy::too_many_arguments)]
    pub fn boss_bandit_ability_started(
        &mut self,
        tick: i32,
        unit: i32,
        action: &str,
        phase: i32,
        warp_tick: i32,
        lock_tick: i32,
        requests: &[bool],
    ) {
        let args = vec![
            r(unit),
            s(action),
            i(phase),
            i(warp_tick),
            i(lock_tick),
            bools(requests),
        ];
        self.record("bossBanditAbilityStarted", tick, args);
    }

    pub fn boss_bandit_ability_stepped(
        &mut self,
        tick: i32,
        unit: i32,
        locked: bool,
        release_ms: i32,
        calls: &[String],
    ) {
        let args = vec![r(unit), b(locked), i(release_ms), strs(calls)];
        self.record("bossBanditAbilityStepped", tick, args);
    }

    pub fn tag_word_changed(&mut self, tick: i32, entity: i32, word: i64) {
        self.record("tagWordChanged", tick, vec![r(entity), l(word)]);
    }
}
