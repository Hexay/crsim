//! The arena (g-p): ghosts, groups, guards, kills, morphs, projectiles.

use crate::battle::unit::buff_data::BuffData;
use crate::battle::unit::world_observer::EventValue;
use crate::pathfinding::combat::area_damage::Area;
use crate::pathfinding::combat::damage_result::DamageResult;

use super::WorldEvents;
use super::values::*;

impl WorldEvents {
    pub fn ghost_area_made(&mut self, tick: i32, ghost: i32, area: i32, target: Option<i32>) {
        self.record("ghostAreaMade", tick, vec![r(ghost), r(area), or(target)]);
    }

    pub fn ghost_summon_made(&mut self, tick: i32, area: i32, summon: i32) {
        self.record("ghostSummonMade", tick, vec![r(area), r(summon)]);
    }

    pub fn ghost_summon_spawned(&mut self, tick: i32, area: i32, summon: i32) {
        self.record("ghostSummonSpawned", tick, vec![r(area), r(summon)]);
    }

    pub fn group_unlinked(&mut self, tick: i32, source: i32, child: i32) {
        self.record("groupUnlinked", tick, vec![r(source), r(child)]);
    }

    pub fn guard_registered(&mut self, tick: i32, guard: i32) {
        self.record("guardRegistered", tick, vec![r(guard)]);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn guard_started(
        &mut self,
        tick: i32,
        area_effect: i32,
        action: &str,
        phase: i32,
        guard: i32,
        x: i32,
        y: i32,
        to_x: i32,
        to_y: i32,
    ) {
        let args = vec![
            r(area_effect),
            s(action),
            i(phase),
            r(guard),
            i(x),
            i(y),
            i(to_x),
            i(to_y),
        ];
        self.record("guardStarted", tick, args);
    }

    pub fn kamikaze_drained(
        &mut self,
        tick: i32,
        unit: i32,
        damage: i32,
        hit_points_before: i32,
        result: &DamageResult,
    ) {
        let args = vec![
            r(unit),
            i(damage),
            i(hit_points_before),
            damage_result(result),
        ];
        self.record("kamikazeDrained", tick, args);
    }

    pub fn kamikaze_killed(&mut self, tick: i32, unit: i32, damage: i32, result: &DamageResult) {
        self.record(
            "kamikazeKilled",
            tick,
            vec![r(unit), i(damage), damage_result(result)],
        );
    }

    pub fn killed_done_scheduled(
        &mut self,
        tick: i32,
        killer: i32,
        killed: i32,
        action: &str,
        in_pending_pass: bool,
    ) {
        let args = vec![r(killer), r(killed), s(action), b(in_pending_pass)];
        self.record("killedDoneScheduled", tick, args);
    }

    pub fn morphed(&mut self, tick: i32, old: i32, made: i32) {
        self.record("morphed", tick, vec![r(old), r(made)]);
    }

    pub fn parent_left(&mut self, tick: i32, rider: i32, parent: i32) {
        self.record("parentLeft", tick, vec![r(rider), r(parent)]);
    }

    pub fn projectile_area_damaged(
        &mut self,
        tick: i32,
        projectile: i32,
        area: &Area,
        outcome: EventValue,
    ) {
        self.record(
            "projectileAreaDamaged",
            tick,
            vec![r(projectile), damage_area(area), outcome],
        );
    }

    pub fn projectile_area_effect(&mut self, tick: i32, projectile: i32, area_effect: i32) {
        self.record(
            "projectileAreaEffect",
            tick,
            vec![r(projectile), r(area_effect)],
        );
    }

    pub fn projectile_buff(
        &mut self,
        tick: i32,
        projectile: i32,
        buff: &BuffData,
        time: i32,
        targets: &[i32],
    ) {
        let args = vec![r(projectile), buff_data(buff), i(time), refs(targets)];
        self.record("projectileBuff", tick, args);
    }
}
