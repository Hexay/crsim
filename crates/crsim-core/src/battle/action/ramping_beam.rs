//! ActionRampingBeamAttack (client 17.456 only): up to MaxBeams beams, each holding its own target
//! and stepping through DamageStages. libg: loader 0x11b1490, update 0x12e33c0, search 0x12f7a40.

use std::sync::Arc;

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_instance::{self as instance, ActionInstance};
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::action_run::Run;
use crate::battle::action::battle_action::Action;
use crate::battle::action::take_damage::Damage;
use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::unit::battle_validator_queries::BattleValidatorQueries;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::hit_queue;
use crate::pathfinding::grid::pathfinding_globals;
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::grid_entity_state;
use crate::pathfinding::math::fixed_math;
use crate::pathfinding::target::{range_test, reference_validator};

const STEP_MS: i32 = 50;
/// globals.json (true in every 17.456 stamp); libg loads it to globals+0x447 at 0x111fb7c.
const LOGIC_INFERNO_RESET_ON_SHIELD_LOST: bool = true;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "RampingBeamAttack$Columns", rename_all = "camelCase")]
pub struct RampingBeamColumns {
    pub max_beams: i32,
    pub range: i32,
    pub load_time_ms: i32,
    pub hit_speed_ms: i32,
    pub stage_durations_ms: Vec<i32>,
    pub damage_stages: Vec<Damage>,
    pub target_filter: Arc<GameObjectFilter>,
    pub reset_on_shield_lost: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "RampingBeamAttack", rename_all = "camelCase")]
pub struct RampingBeamAttack {
    pub row: ActionRow,
    pub columns: RampingBeamColumns,
}

impl RampingBeamAttack {
    pub fn new(row: ActionRow, columns: RampingBeamColumns) -> Self {
        RampingBeamAttack { row, columns }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        _holder: EntityRef,
        _instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let beams = (0..self.columns.max_beams).map(|_| Beam::idle(self.columns.load_time_ms)).collect();
        Some(ActionInstance::new(w, me, Run::RampingBeamRun(Box::new(RampingBeamRun { beams }))))
    }

    /// libg 0x11b1288: the stage whose duration the elapsed time has not yet passed; the last one after.
    fn stage(&self, mut elapsed: i32) -> usize {
        let durations = &self.columns.stage_durations_ms;
        for (i, &d) in durations.iter().enumerate() {
            if d > elapsed {
                return i;
            }
            elapsed -= d;
        }
        durations.len()
    }
}

#[derive(Clone, Debug)]
struct Beam {
    target: i32,
    elapsed_ms: i32,
    timer_ms: i32,
    shield: i32,
}

impl Beam {
    fn idle(load_time_ms: i32) -> Self {
        Beam { target: -1, elapsed_ms: 0, timer_ms: -load_time_ms, shield: 0 }
    }
}

#[derive(Clone, Debug, Default)]
pub struct RampingBeamRun {
    beams: Vec<Beam>,
}

fn hit_points(w: &BattleWorld, e: EntityRef) -> (i32, i32) {
    w.we(e).hit_points.as_ref().map_or((0, 0), |hp| (hp.hit_points, hp.shield))
}

/// libg 0x12f5ecc: the holder's targeting accepts the object. Its hp test (vt+0x138) is skipped under the
/// alive-check bypass (+0x3c), so a beam keeps a target that died this tick until it is removed (trace QT017152).
fn valid(w: &BattleWorld, holder: EntityRef, target: EntityRef) -> bool {
    let only_buildings = w.we(holder).data.target_only_buildings;
    let queries = BattleValidatorQueries { w };
    let t = &w.we(holder).targeting;
    if !t.alive_check_bypass && !w.grid(target).alive {
        return false;
    }
    reference_validator::shared_validate(t, Some(target), false, only_buildings, false, false, w, &queries)
}

impl RampingBeamRun {
    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let me = instance::action(w, holder, serial);
        let tree = w.tree(me.tree);
        let Action::RampingBeamAttack(a) = tree.get(me.id) else {
            unreachable!("a RampingBeamRun's action is a RampingBeamAttack")
        };
        let c = &a.columns;
        let view = &w.we(holder).view;
        let no_attack = (view.flags & view.flag_bits.no_attack()) != 0;
        // 0x12e33c0 gates on GameObject_targetingIfEnabled: the combat gate switches targeting off under a freeze.
        let targeting_off = !w.we(holder).base.is_active(0);
        let blocked = targeting_off
            || no_attack
            || view.state == grid_entity_state::DEPLOYING
            || hit_points(w, holder).0 < 1;
        let step = w.we(holder).buffs.hit_speed(STEP_MS);
        if blocked {
            self.beams.iter_mut().for_each(|b| *b = Beam::idle(c.load_time_ms));
            return;
        }
        let radius = if pathfinding_globals::ADD_CHARACTER_RANGE_TO_RADIUS { view.collision_radius } else { 0 };
        let (x, y) = (view.x, view.y);
        let range = c.range + radius;
        let mut taken = Vec::new();
        for b in &mut self.beams {
            let kept = w.live_object(b.target).filter(|&t| {
                valid(w, holder, t) && range_test::range_test(t, x, y, range, 0, false, w)
            });
            match kept {
                Some(t) => taken.push(w.base_id(t)),
                None => *b = Beam::idle(c.load_time_ms),
            }
        }
        if step < 1 {
            return;
        }
        for i in 0..self.beams.len() {
            let target = match w.live_object(self.beams[i].target) {
                Some(t) => t,
                None => match nearest(w, holder, x, y, range, &c.target_filter, &mut taken) {
                    Some(t) => {
                        self.beams[i].target = w.base_id(t);
                        self.beams[i].shield = hit_points(w, t).1;
                        t
                    }
                    None => continue,
                },
            };
            let b = &mut self.beams[i];
            if c.reset_on_shield_lost
                && LOGIC_INFERNO_RESET_ON_SHIELD_LOST
                && b.shield >= 1
                && hit_points(w, target).1 == 0
            {
                b.elapsed_ms = 0;
                b.timer_ms = -c.load_time_ms;
            }
            b.elapsed_ms += step;
            b.timer_ms += step;
            while b.timer_ms >= 0 && hit_points(w, target).0 >= 1 {
                b.timer_ms -= c.hit_speed_ms;
                let stage = a.stage(b.elapsed_ms).min(c.damage_stages.len() - 1);
                hit_queue::queue_action_damage(w, Some(holder), target, &c.damage_stages[stage], 0);
            }
            b.shield = hit_points(w, target).1;
        }
    }
}

/// libg 0x12f7a40: the nearest valid object in reach by squared distance less the object's
/// reduction, skipping taken ids; an invalid pick is taken too and the search repeats.
fn nearest(
    w: &BattleWorld,
    holder: EntityRef,
    x: i32,
    y: i32,
    reach: i32,
    filter: &GameObjectFilter,
    taken: &mut Vec<i32>,
) -> Option<EntityRef> {
    let side = w.we(holder).side();
    let name = w.we(holder).data.name.clone();
    let found = w.object_query_from(x, y, side, &name, reach, filter, true);
    loop {
        let mut best = None;
        let mut best_distance = i32::MAX;
        for &e in &found {
            if taken.contains(&w.base_id(e)) {
                continue;
            }
            let g = w.grid(e);
            let reduced = (fixed_math::squared_distance(g.x, g.y, x, y) - g.squared_distance_reduction).max(0);
            if reduced < best_distance {
                best_distance = reduced;
                best = Some(e);
            }
        }
        let pick = best?;
        taken.push(w.base_id(pick));
        if valid(w, holder, pick) {
            return Some(pick);
        }
    }
}
