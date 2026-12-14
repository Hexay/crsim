//! ExecutionerEvoProjectile's run, held by an ActionInstance as a `Run` variant.

use crate::battle::action::action_holder;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::battle_action::Action;
use crate::battle::action::executioner_evo_projectile::ExecutionerEvoProjectile;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::combat::level_scaling;
use crate::pathfinding::combat::rarity_table::RarityTable;
use crate::pathfinding::combat::scaling_globals::ScalingGlobals;
use crate::pathfinding::combat::scaling_mode::ScalingMode;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::math::fixed_math;

#[derive(Clone, Debug)]
pub struct ExecutionerRun {
    pub row: ActionRef,
    pub axe: EntityRef,
    pub packed_level: i32,
    pub rarity: RarityTable,
    pub last_hit_id: i32,
}

/// The run's row, read from its tree.
fn row(w: &BattleWorld, r: ActionRef) -> ExecutionerEvoProjectile {
    match w.tree(r.tree).get(r.id) {
        Action::ExecutionerEvoProjectile(a) => a.clone(),
        _ => panic!("an ExecutionerRun runs an ExecutionerEvoProjectile"),
    }
}

impl ExecutionerRun {
    pub fn new(w: &mut BattleWorld, row: ActionRef, axe: EntityRef) -> Self {
        let p = w.proj(axe);
        ExecutionerRun {
            row,
            axe,
            packed_level: p.packed_level,
            rarity: p.data.rarity,
            last_hit_id: -1,
        }
    }

    pub fn update(&mut self, _w: &mut BattleWorld, _holder: EntityRef, _serial: u32) {}
}

pub fn damage(
    w: &mut BattleWorld,
    run: &mut ExecutionerRun,
    damage: i32,
    hit_id: i32,
    target: Option<EntityRef>,
) -> i32 {
    run.last_hit_id = hit_id;
    let (tick, axe) = (w.tick(), w.base_id(run.axe));
    let Some(target) = target else {
        w.events.axe_damage(tick, axe, None, hit_id, damage, damage, None, false);
        return damage;
    };
    let row = row(w, run.row);
    let edge = edge_distance(w, run, target);
    let strong = edge < row.strong_damage_range;
    let amount = level_scaling::scale(
        &ScalingGlobals::standard(),
        if strong { row.strong_damage } else { row.damage },
        run.packed_level,
        ScalingMode::CardDamage,
        Some(&run.rarity),
    );
    let target_id = w.base_id(target);
    w.events
        .axe_damage(tick, axe, Some(target_id), hit_id, damage, amount, Some(edge), strong);
    amount
}

pub fn hit(w: &mut BattleWorld, run: &mut ExecutionerRun, hit_id: i32, target: Option<EntityRef>) {
    let Some(target) = target.filter(|_| run.last_hit_id == hit_id) else {
        return;
    };
    let row = row(w, run.row);
    let strong = edge_distance(w, run, target) < row.strong_damage_range;
    if !strong {
        return;
    }
    if let Some(id) = row.strong_hit_action {
        let action = run.row.sibling(id);
        let name = w.tree(action.tree).get(action.id).name().to_owned();
        let (tick, axe, target_id) = (w.tick(), w.base_id(run.axe), w.base_id(target));
        w.events.axe_hit_action(tick, axe, target_id, &name, hit_id);
        action_holder::holder_mut(w, target);
        action_holder::schedule_caused(w, target, action, 0, false, Some(target));
    }
    let p = w.proj(run.axe);
    let mut half = p.data.pingpong_visual_time_ms;
    half = (half + if half < 0 { 1 } else { 0 }) >> 1;
    if p.pingpong_time_ms < half {
        let (sx, sy) = (p.start_x, p.start_y);
        w.axe_push(run.axe, target, sx, sy, row.first_strong_hit_pushback, hit_id);
    }
}

pub fn edge_distance(w: &BattleWorld, run: &ExecutionerRun, target: EntityRef) -> i32 {
    let p = w.proj(run.axe);
    let at = &w.we(target).view;
    let squared = fixed_math::guarded_sum_of_squares(at.x - p.start_x, at.y - p.start_y);
    fixed_math::isqrt(squared) - at.collision_radius
}
