//! The arena (p-w): impacts, riders, rolls, tethers, typed hits, warps.

use crate::pathfinding::combat::damage_result::DamageResult;

use super::WorldEvents;
use super::values::*;

impl WorldEvents {
    pub fn projectile_deflected(
        &mut self,
        tick: i32,
        deflector: i32,
        projectile: i32,
        parent: i32,
        source: Option<i32>,
    ) {
        let args = vec![r(deflector), r(projectile), r(parent), or(source)];
        self.record("projectileDeflected", tick, args);
    }

    pub fn projectile_impacted(
        &mut self,
        tick: i32,
        projectile: i32,
        target: i32,
        damage: i32,
        result: &DamageResult,
    ) {
        let args = vec![r(projectile), r(target), i(damage), damage_result(result)];
        self.record("projectileImpacted", tick, args);
    }

    pub fn projectile_launched(&mut self, tick: i32, projectile: i32) {
        self.record("projectileLaunched", tick, vec![r(projectile)]);
    }

    pub fn projectiles_dropped(&mut self, tick: i32, unit: i32, projectiles: &[String]) {
        self.record("projectilesDropped", tick, vec![r(unit), strs(projectiles)]);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn reference_dropped_on_hit(
        &mut self,
        tick: i32,
        unit: i32,
        hit: i32,
        via: Option<i32>,
        kills: bool,
        active: bool,
        dropped: Option<i32>,
    ) {
        let args = vec![r(unit), r(hit), or(via), b(kills), b(active), or(dropped)];
        self.record("referenceDroppedOnHit", tick, args);
    }

    pub fn reflected_hit(
        &mut self,
        tick: i32,
        reflector: i32,
        struck: i32,
        damage: i32,
        result: &DamageResult,
    ) {
        let args = vec![r(reflector), r(struck), i(damage), damage_result(result)];
        self.record("reflectedHit", tick, args);
    }

    pub fn rider_attached(&mut self, tick: i32, parent: i32, rider: i32, index: i32, angle: i32) {
        self.record(
            "riderAttached",
            tick,
            vec![r(parent), r(rider), i(index), i(angle)],
        );
    }

    pub fn ring_lane_asked(&mut self, tick: i32, source: i32, x: i32, y: i32, lane: i32) {
        self.record("ringLaneAsked", tick, vec![r(source), i(x), i(y), i(lane)]);
    }

    pub fn roll_buffed(
        &mut self,
        tick: i32,
        projectile: i32,
        target: i32,
        buff: &str,
        time_ms: i32,
    ) {
        self.record(
            "rollBuffed",
            tick,
            vec![r(projectile), r(target), s(buff), i(time_ms)],
        );
    }

    pub fn shield_lost_scheduled(
        &mut self,
        tick: i32,
        unit: i32,
        action: &str,
        cause: Option<i32>,
        in_pending_pass: bool,
    ) {
        let args = vec![r(unit), s(action), or(cause), b(in_pending_pass)];
        self.record("shieldLostScheduled", tick, args);
    }

    pub fn spawn_ordered(
        &mut self,
        tick: i32,
        area_effect: i32,
        order: &[i32],
        state_before: i32,
        state_after: i32,
    ) {
        let args = vec![r(area_effect), ints(order), i(state_before), i(state_after)];
        self.record("spawnOrdered", tick, args);
    }

    pub fn tether_activated(&mut self, tick: i32, owner: i32, target: i32, action: &str) {
        self.record(
            "tetherActivated",
            tick,
            vec![r(owner), r(target), s(action)],
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn tether_hit(
        &mut self,
        tick: i32,
        owner: i32,
        target: i32,
        damage: i32,
        direction_x: i32,
        direction_y: i32,
        result: &DamageResult,
    ) {
        let args = vec![
            r(owner),
            r(target),
            i(damage),
            i(direction_x),
            i(direction_y),
            damage_result(result),
        ];
        self.record("tetherHit", tick, args);
    }

    pub fn tether_hit_action(&mut self, tick: i32, owner: i32, target: i32, action: &str) {
        self.record(
            "tetherHitAction",
            tick,
            vec![r(owner), r(target), s(action)],
        );
    }

    pub fn typed_hit_dealt(
        &mut self,
        tick: i32,
        source: Option<i32>,
        target: i32,
        amount: i32,
        damage_id: i32,
        result: &DamageResult,
    ) {
        let args = vec![
            or(source),
            r(target),
            i(amount),
            i(damage_id),
            damage_result(result),
        ];
        self.record("typedHitDealt", tick, args);
    }

    pub fn undelivered_cost_returned(
        &mut self,
        tick: i32,
        unit: i32,
        mana: i32,
        elixir_before: i32,
        elixir_after: i32,
    ) {
        let args = vec![r(unit), i(mana), i(elixir_before), i(elixir_after)];
        self.record("undeliveredCostReturned", tick, args);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn warped(
        &mut self,
        tick: i32,
        unit: i32,
        action: &str,
        phase: i32,
        from_x: i32,
        from_y: i32,
        reference_before: Option<&str>,
    ) {
        let args = vec![
            r(unit),
            s(action),
            i(phase),
            i(from_x),
            i(from_y),
            os(reference_before),
        ];
        self.record("warped", tick, args);
    }
}
