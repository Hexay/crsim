//! Buff hooks, applications, removals and the area effect visit.

use crate::battle::unit::buff_data::BuffData;
use crate::battle::unit::world_observer::EventValue;
use crate::pathfinding::combat::area_damage::Area;

use super::WorldEvents;
use super::values::*;

impl WorldEvents {
    pub fn buff_hook_scheduled(
        &mut self,
        tick: i32,
        carrier: i32,
        buff: EventValue,
        action: &str,
        start: bool,
    ) {
        self.record(
            "buffHookScheduled",
            tick,
            vec![r(carrier), buff, s(action), b(start)],
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn hit_counted(
        &mut self,
        tick: i32,
        attacker: i32,
        target: i32,
        before: i32,
        after: i32,
        buff: Option<&str>,
        time_ms: i32,
    ) {
        let args = vec![
            r(attacker),
            r(target),
            i(before),
            i(after),
            os(buff),
            i(time_ms),
        ];
        self.record("hitCounted", tick, args);
    }

    pub fn buff_applied(&mut self, tick: i32, target: i32, buff: EventValue) {
        self.record("buffApplied", tick, vec![r(target), buff]);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn buff_handed_over(
        &mut self,
        tick: i32,
        parent: i32,
        rider: i32,
        buff: &BuffData,
        time: i32,
        packed_level: i32,
        source: Option<i32>,
        instances: EventValue,
        held_before: &[String],
    ) {
        let args = vec![
            r(parent),
            r(rider),
            buff_data(buff),
            i(time),
            i(packed_level),
            or(source),
            instances,
            hash_set_order(held_before),
        ];
        self.record("buffHandedOver", tick, args);
    }

    pub fn buff_refreshed(
        &mut self,
        tick: i32,
        target: i32,
        buff: EventValue,
        before: i32,
        source: Option<i32>,
    ) {
        self.record(
            "buffRefreshed",
            tick,
            vec![r(target), buff, i(before), or(source)],
        );
    }

    pub fn attack_count_read(&mut self, tick: i32, context: i32, attack_time_ms: i32, count: i32) {
        self.record(
            "attackCountRead",
            tick,
            vec![r(context), i(attack_time_ms), i(count)],
        );
    }

    pub fn life_condition_asked(&mut self, tick: i32, carrier: i32, buff: EventValue, answer: i32) {
        self.record(
            "lifeConditionAsked",
            tick,
            vec![r(carrier), buff, i(answer)],
        );
    }

    pub fn buff_removed(&mut self, tick: i32, target: i32, buff: EventValue) {
        self.record("buffRemoved", tick, vec![r(target), buff]);
    }

    pub fn area_pulled(&mut self, tick: i32, area_effect: i32, pulls: EventValue) {
        self.record("areaPulled", tick, vec![r(area_effect), pulls]);
    }

    pub fn area_effect_launched(
        &mut self,
        tick: i32,
        area_effect: i32,
        hit: i32,
        bound: i32,
        choice: EventValue,
        projectile: Option<i32>,
    ) {
        let args = vec![r(area_effect), i(hit), i(bound), choice, or(projectile)];
        self.record("areaEffectLaunched", tick, args);
    }

    pub fn area_effect_admitted(&mut self, tick: i32, area_effect: i32) {
        self.record("areaEffectAdmitted", tick, vec![r(area_effect)]);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn area_effect_updated(
        &mut self,
        tick: i32,
        area_effect: i32,
        before: i32,
        after: i32,
        hits: i32,
        radius: i32,
        damages: &[i32],
    ) {
        let args = vec![
            r(area_effect),
            i(before),
            i(after),
            i(hits),
            i(radius),
            ints(damages),
        ];
        self.record("areaEffectUpdated", tick, args);
    }

    pub fn area_effect_damaged(
        &mut self,
        tick: i32,
        area_effect: i32,
        area: &Area,
        outcome: EventValue,
    ) {
        self.record(
            "areaEffectDamaged",
            tick,
            vec![r(area_effect), damage_area(area), outcome],
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn area_effect_filter_hit(
        &mut self,
        tick: i32,
        area_effect: i32,
        x: i32,
        y: i32,
        radius: i32,
        half_width: i32,
        half_height: i32,
    ) {
        let args = vec![
            r(area_effect),
            i(x),
            i(y),
            i(radius),
            i(half_width),
            i(half_height),
        ];
        self.record("areaEffectFilterHit", tick, args);
    }

    pub fn action_projectile_launched(
        &mut self,
        tick: i32,
        owner: i32,
        action: &str,
        phase: i32,
        projectile: i32,
    ) {
        let args = vec![r(owner), s(action), i(phase), r(projectile)];
        self.record("actionProjectileLaunched", tick, args);
    }
}
