//! The arena (a-c): snapshots, area effects, hits, buffs, champions.

use crate::battle::unit::buff_data::BuffData;
use crate::battle::unit::world_observer::EventValue;
use crate::pathfinding::combat::damage_result::DamageResult;

use super::WorldEvents;
use super::values::*;

impl WorldEvents {
    /// The event log drops the bulk snapshot events; the state stream holds them.
    pub fn after_post_hooks(&mut self, _tick: i32, _present: &[i32], _projectiles: &[i32]) {}

    /// The event log drops the bulk snapshot events; the state stream holds them.
    pub fn after_pre_pass(&mut self, _tick: i32, _present: &[i32]) {}

    pub fn area_buff(
        &mut self,
        tick: i32,
        area_effect: i32,
        buff: &BuffData,
        time: i32,
        targets: &[i32],
    ) {
        let args = vec![r(area_effect), buff_data(buff), i(time), refs(targets)];
        self.record("areaBuff", tick, args);
    }

    pub fn area_effect_created(
        &mut self,
        tick: i32,
        area_effect: i32,
        how: &str,
        source: Option<&str>,
    ) {
        self.record(
            "areaEffectCreated",
            tick,
            vec![r(area_effect), s(how), os(source)],
        );
    }

    pub fn area_effect_hit(
        &mut self,
        tick: i32,
        area_effect: i32,
        victim: i32,
        damage: i32,
        result: &DamageResult,
    ) {
        let args = vec![r(area_effect), r(victim), i(damage), damage_result(result)];
        self.record("areaEffectHit", tick, args);
    }

    pub fn area_effect_removed(&mut self, tick: i32, area_effect: i32) {
        self.record("areaEffectRemoved", tick, vec![r(area_effect)]);
    }

    pub fn area_effect_spawned(
        &mut self,
        tick: i32,
        owner: i32,
        action: &str,
        phase: i32,
        source: i32,
        area_effect: i32,
    ) {
        let args = vec![r(owner), s(action), i(phase), r(source), r(area_effect)];
        self.record("areaEffectSpawned", tick, args);
    }

    pub fn area_hit(
        &mut self,
        tick: i32,
        attacker: i32,
        victim: i32,
        damage: i32,
        hit_id: i32,
        result: &DamageResult,
    ) {
        let args = vec![
            r(attacker),
            r(victim),
            i(damage),
            i(hit_id),
            damage_result(result),
        ];
        self.record("areaHit", tick, args);
    }

    pub fn area_spawned(
        &mut self,
        tick: i32,
        area_effect: i32,
        child: i32,
        retries: i32,
        state_after: i32,
    ) {
        let args = vec![r(area_effect), r(child), i(retries), i(state_after)];
        self.record("areaSpawned", tick, args);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn axe_pushed(
        &mut self,
        tick: i32,
        axe: i32,
        target: i32,
        x: i32,
        y: i32,
        distance: i32,
        hit_id: i32,
    ) {
        self.record(
            "axePushed",
            tick,
            vec![r(axe), r(target), i(x), i(y), i(distance), i(hit_id)],
        );
    }

    pub fn bomb_dropped(
        &mut self,
        tick: i32,
        area: i32,
        action: &str,
        phase: i32,
        projectile: i32,
        lifetime: i32,
    ) {
        let args = vec![r(area), s(action), i(phase), r(projectile), i(lifetime)];
        self.record("bombDropped", tick, args);
    }

    pub fn buff_damaged(
        &mut self,
        tick: i32,
        target: i32,
        buff: EventValue,
        damage: i32,
        hit_points_before: i32,
        result: &DamageResult,
    ) {
        let args = vec![
            r(target),
            buff,
            i(damage),
            i(hit_points_before),
            damage_result(result),
        ];
        self.record("buffDamaged", tick, args);
    }

    pub fn buff_death_spawn(&mut self, tick: i32, dying: i32, buff: EventValue, made: &[i32]) {
        self.record("buffDeathSpawn", tick, vec![r(dying), buff, refs(made)]);
    }

    pub fn buff_healed(
        &mut self,
        tick: i32,
        target: i32,
        buff: EventValue,
        amount: i32,
        hit_points_before: i32,
    ) {
        self.record(
            "buffHealed",
            tick,
            vec![r(target), buff, i(amount), i(hit_points_before)],
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn buff_spawned(
        &mut self,
        tick: i32,
        owner: i32,
        action: &str,
        buff: &BuffData,
        time: i32,
        packed_level: i32,
        source: i32,
    ) {
        let args = vec![
            r(owner),
            s(action),
            buff_data(buff),
            i(time),
            i(packed_level),
            r(source),
        ];
        self.record("buffSpawned", tick, args);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn card_play_heard(
        &mut self,
        tick: i32,
        owner: i32,
        action: &str,
        side: i32,
        played: &str,
        deployed: &str,
        total: i32,
        scheduled: Option<&str>,
    ) {
        let args = vec![
            r(owner),
            s(action),
            i(side),
            s(played),
            s(deployed),
            i(total),
            os(scheduled),
        ];
        self.record("cardPlayHeard", tick, args);
    }

    pub fn champion_handed_over(&mut self, tick: i32, source: i32, child: i32) {
        self.record("championHandedOver", tick, vec![r(source), r(child)]);
    }

    pub fn champion_refunded(
        &mut self,
        tick: i32,
        slot: EventValue,
        mana: i32,
        elixir_before: i32,
        elixir_after: i32,
    ) {
        let args = vec![slot, i(mana), i(elixir_before), i(elixir_after)];
        self.record("championRefunded", tick, args);
    }
}
