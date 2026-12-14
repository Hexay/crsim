//! The arena (c-e): spawns, clones, damage, deaths and removals.

use crate::pathfinding::combat::damage_result::DamageResult;

use super::WorldEvents;
use super::values::*;

impl WorldEvents {
    pub fn character_spawned(
        &mut self,
        tick: i32,
        source: i32,
        child: i32,
        created_x: i32,
        created_y: i32,
    ) {
        let args = vec![r(source), r(child), i(created_x), i(created_y)];
        self.record("characterSpawned", tick, args);
    }

    pub fn circle_killed(&mut self, tick: i32, target: i32, radius: i32) {
        self.record("circleKilled", tick, vec![r(target), i(radius)]);
    }

    pub fn clearing_killed(&mut self, tick: i32, target: i32) {
        self.record("clearingKilled", tick, vec![r(target)]);
    }

    pub fn cloned(
        &mut self,
        tick: i32,
        original: i32,
        clone: i32,
        instigator: i32,
        registration_visits: &[i32],
    ) {
        let args = vec![
            r(original),
            r(clone),
            r(instigator),
            ints(registration_visits),
        ];
        self.record("cloned", tick, args);
    }

    pub fn damage_dealt(&mut self, tick: i32, target: i32, damage: i32, result: &DamageResult) {
        self.record(
            "damageDealt",
            tick,
            vec![r(target), i(damage), damage_result(result)],
        );
    }

    pub fn death_elixir_paid(&mut self, tick: i32, dying: i32, side: i32, amount: i32) {
        self.shown_gains[(side & 1) as usize] += amount;
        self.record("deathElixirPaid", tick, vec![r(dying), i(side), i(amount)]);
    }

    pub fn death_hooks_scheduled(
        &mut self,
        tick: i32,
        dying: i32,
        attacker: Option<i32>,
        side: i32,
        hooks: &[String],
        in_pending_pass: bool,
    ) {
        let args = vec![
            r(dying),
            or(attacker),
            i(side),
            strs(hooks),
            b(in_pending_pass),
        ];
        self.record("deathHooksScheduled", tick, args);
    }

    pub fn death_mana_paid(&mut self, tick: i32, dying: i32, side: i32, amount: i32) {
        self.shown_gains[(side & 1) as usize] += amount;
        self.record("deathManaPaid", tick, vec![r(dying), i(side), i(amount)]);
    }

    pub fn death_projectile_launched(&mut self, tick: i32, dying: i32, projectile: i32) {
        self.record(
            "deathProjectileLaunched",
            tick,
            vec![r(dying), r(projectile)],
        );
    }

    pub fn decay_died(&mut self, tick: i32, entity: i32, hit_points_before: i32) {
        self.record("decayDied", tick, vec![r(entity), i(hit_points_before)]);
    }

    pub fn deploy_pushed(
        &mut self,
        tick: i32,
        unit: i32,
        radius: i32,
        distance: i32,
        found: &[i32],
        pushed: &[i32],
    ) {
        let args = vec![r(unit), i(radius), i(distance), refs(found), refs(pushed)];
        self.record("deployPushed", tick, args);
    }

    pub fn destroyed_listening(&mut self, tick: i32, owner: i32, action: &str, listening: bool) {
        self.record(
            "destroyedListening",
            tick,
            vec![r(owner), s(action), b(listening)],
        );
    }

    pub fn destroyed_noticed(&mut self, tick: i32, dying: i32, listeners: i32) {
        self.record("destroyedNoticed", tick, vec![r(dying), i(listeners)]);
    }

    pub fn died_at_removal(&mut self, tick: i32, entity: i32) {
        self.record("diedAtRemoval", tick, vec![r(entity)]);
    }

    pub fn drag_state_set(
        &mut self,
        tick: i32,
        projectile: i32,
        unit: i32,
        old_state: i32,
        new_state: i32,
    ) {
        self.record(
            "dragStateSet",
            tick,
            vec![r(projectile), r(unit), i(old_state), i(new_state)],
        );
    }

    pub fn drained(&mut self, tick: i32, target_id: i32, damage: i32, hit_points: i32, died: bool) {
        self.record(
            "drained",
            tick,
            vec![r(target_id), i(damage), i(hit_points), b(died)],
        );
    }

    pub fn entity_removed(&mut self, tick: i32, removed: i32) {
        self.record("entityRemoved", tick, vec![r(removed)]);
    }
}
