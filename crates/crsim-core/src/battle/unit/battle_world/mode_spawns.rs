// Native-derived.
//! A game mode's SpawnCharacter waves. Each wave lands on alternating lanes for both sides at the
//! side's king level, one unit per update; RampUpSpawnCount multiplies the row's count by the
//! timeline's elixir rate (Count × (rate + 1)). The clock is the world's own update count, which the
//! tiebreaker holds once the field is clear; DeployDelay is not read. A unit is made in the holder's
//! post pass, after every other unit moved, and takes one push step there (`creation_push`).

use super::BattleWorld;
use crate::battle::data::battle_records::ModeSpawnRow;
use crate::battle::entity_holder;
use crate::battle::unit::character_entity;
use crate::battle::unit::world_entity::thrown;
use crate::pathfinding::combat::packed_level;
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::math::fixed_math;
use crate::pathfinding::r#move::contact_rule;

/// Side 1's lane x by wave parity; side 0 mirrors it unless the row spawns on the same side.
const LANES: [i32; 2] = [4500, 13500];
const ARENA_X: i32 = 18000;
const ARENA_Y: i32 = 32000;
const BACK_Y: i32 = 1000;
// push_pass.rs's STATIC_RADIUS_CLAMP and MAX_OVERLAP; displacement.rs's push clamp.
const STATIC_RADIUS_CLAMP: i32 = 500;
const MAX_OVERLAP: i32 = 300;
const PUSH_CLAMP_LENGTH: i32 = 150;
const PUSH_CLAMP_SQUARED: i32 = 22501;

#[derive(Clone, Debug)]
pub struct ModeSpawn {
    row: ModeSpawnRow,
    king_levels: [i32; 2],
    wave: i32,
    updates: i32,
    /// (update, side, x, y) of the units still to come.
    pending: Vec<(i32, i32, i32, i32)>,
}

impl BattleWorld {
    /// Arms the Ladder match's mode spawns, if its row has a SpawnCharacter.
    pub fn start_mode_spawns(&mut self) {
        let Some(mode) = self.ladder.as_ref().map(|l| l.game_mode.clone()) else { return };
        let Ok(Some(row)) = self.records().game_mode_spawn(&mode) else { return };
        let mut king_levels = [0; 2];
        for side in 0..2 {
            let king = self.king_tower(side).expect("a king tower");
            king_levels[side as usize] = packed_level::level(self.we(king).packed_level);
        }
        self.mode_spawn = Some(ModeSpawn { row, king_levels, wave: 0, updates: 0, pending: Vec::new() });
    }

    /// One update's spawns, added in the holder's post pass; the holder's cleanup admits them.
    pub fn run_mode_spawns_in_post_pass(&mut self) {
        let Some(mut spawn) = self.mode_spawn.take() else { return };
        // F8 (crafted 115025): the tiebreaker's clearing steps update, its held steps don't (wave @6144).
        let update = spawn.updates;
        spawn.updates += 1;
        let row = &spawn.row;
        // Made after the units' visits, a unit is first seen at StartDelay/50 and deploys in 20 ticks.
        if update == row.start_delay_ms / 50 - 1 + spawn.wave * (row.interval_ms / 50) {
            let rate = self.ladder.as_ref().map_or(0, |l| l.timeline.rate);
            let count = if row.ramp_up { row.count * (rate + 1) } else { row.count };
            let lane = LANES[(spawn.wave % 2) as usize];
            let x0 = if row.same_side { lane } else { ARENA_X - lane };
            for i in 0..count {
                spawn.pending.push((update + i, 0, x0, BACK_Y));
                spawn.pending.push((update + i, 1, lane, ARENA_Y - BACK_Y));
            }
            spawn.wave += 1;
        }
        let (now, later): (Vec<_>, Vec<_>) = spawn.pending.drain(..).partition(|p| p.0 == update);
        spawn.pending = later;
        if !now.is_empty() {
            let data = thrown(self.records().unit(&spawn.row.character));
            for (_, side, x, y) in now {
                let level = spawn.king_levels[side as usize];
                let unit = character_entity::construct(self, data.clone(), data.name.clone(), side, x, y, level);
                let (push_x, push_y) = self.creation_push(unit);
                let view = self.grid_mut(unit);
                view.x += push_x;
                view.y += push_y;
                entity_holder::add(self, unit);
                character_entity::start(self, unit);
            }
        }
        self.mode_spawn = Some(spawn);
    }

    /// A new unit's one push step: push_pass.rs's sum over the overlapping units, averaged and
    /// clamped as displacement.rs applies it. Units killed this tick and still listed push too.
    fn creation_push(&self, unit: EntityRef) -> (i32, i32) {
        let o = self.grid(unit);
        let (mut sum_x, mut sum_y, mut count) = (0, 0, 0);
        for &other in self.holder.entities() {
            if other == unit || self.as_we(other).is_none() {
                continue;
            }
            let e = self.grid(other);
            if e.collision_radius == 0 || (o.z_total() > 0) == (e.z_total() < 1) {
                continue;
            }
            if (contact_rule::collides(self, other) & 1) == 0 {
                continue;
            }
            let radius = if e.movement_component { o.collision_radius } else { o.collision_radius.min(STATIC_RADIUS_CLAMP) };
            let reach = e.collision_radius + radius;
            let (dx, mut dy) = (o.x - e.x, o.y - e.y);
            if dx.abs() > reach || dy.abs() > reach {
                continue;
            }
            let mut squared = dx * dx + dy * dy;
            if squared == 0 {
                dy = if o.side == 0 { -1 } else { 1 };
                squared = 1;
            }
            if squared > reach * reach {
                continue;
            }
            let distance = fixed_math::isqrt(squared);
            let overlap = (reach - distance).clamp(0, MAX_OVERLAP);
            let magnitude = fixed_math::div_or_zero(overlap * e.mass, o.mass).min(MAX_OVERLAP - 1) + 1;
            sum_x += fixed_math::div_or_zero(magnitude * dx, distance.max(1));
            sum_y += fixed_math::div_or_zero(magnitude * dy, distance.max(1));
            count += 1;
        }
        if count == 0 {
            return (0, 0);
        }
        let mut push = [fixed_math::div_or_zero(sum_x, count), fixed_math::div_or_zero(sum_y, count)];
        if fixed_math::guarded_sum_of_squares(push[0], push[1]) >= PUSH_CLAMP_SQUARED {
            fixed_math::normalize(&mut push, PUSH_CLAMP_LENGTH);
        }
        (push[0], push[1])
    }
}
