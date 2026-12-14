//! An area effect's launch and its chooser, and the pull of an attracting
//! buff (split from reach.rs).

use crate::battle::projectile::projectile_entity::{self as pe, ProjectileEntity};
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::battle::unit::buff_data::BuffData;
use crate::battle::unit::character_entity::MOVEMENT_SLOT;
use crate::battle::unit::world_entity::{layer_air, layer_hovering, thrown};
use crate::battle::unit::world_observer::EventValue;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::index::shape_tests;
use crate::pathfinding::r#move::buff_push;
use crate::pathfinding::r#move::movement_state::MovementState;
use crate::pathfinding::target::reference_validator;

use super::gate::{AreaEffectValidatorQueries, flush};
use super::{Candidate, Choice, Pull};

pub fn launch(w: &mut BattleWorld, me: EntityRef, hit: i32, bound: i32, radius: i32) -> bool {
    let mut choice = None;
    let a = w.aoe(me);
    let (mut sx, mut sy) = (a.x, a.y);
    let data = a.data.clone();
    let mut target = None;
    if data.hit_biggest_targets {
        let chosen = choose(w, me, radius);
        target = chosen.chosen;
        let Some(t) = target else {
            let rendered = chosen.value(w);
            let (tick, id) = (w.tick(), w.base_id(me));
            w.events.area_effect_launched(tick, id, hit, bound, rendered, None);
            return false;
        };
        let tid = w.base_id(t);
        w.aoe_mut(me).struck.push(tid);
        sx = w.we(t).view.x;
        sy = w.we(t).view.y;
        choice = Some(chosen);
    }
    let name = data.projectile.clone().expect("a launched projectile");
    let row = thrown(w.records().projectile(&name));
    w.aoe(me).refuse_clones_spawn(&format!("launches {}", row.name));
    let side = w.aoe(me).side;
    let made = ProjectileEntity::new(w, &row, side);
    let projectile = w.push(Slot::Projectile(Box::new(made)));
    pe::launch_from_area(w, projectile, me, target, sx, sy, data.projectile_start_height, sx, sy);
    w.launch(projectile);
    let rendered = choice.as_ref().map_or(EventValue::Null, |c| c.value(w));
    let (tick, id, pid) = (w.tick(), w.base_id(me), w.base_id(projectile));
    w.events.area_effect_launched(tick, id, hit, bound, rendered, Some(pid));
    true
}

pub fn choose(w: &mut BattleWorld, me: EntityRef, radius: i32) -> Choice {
    w.aoe_mut(me).asking = Some("chooser");
    let a = w.aoe(me);
    let before = a.struck.clone();
    let (x, y) = (a.x, a.y);
    let data = a.data.clone();
    let mut candidates = Vec::new();
    let mut refused = Vec::new();
    let mut best = None;
    let mut most = -1;
    let queries = AreaEffectValidatorQueries::over_world(w, me);
    let views: &BattleWorld = w;
    for live in w.holder.entities().to_vec() {
        let Some(entity) = w.as_we(live) else {
            continue;
        };
        if w.aoe(me).struck.contains(&w.base_id(live)) {
            continue;
        }
        let in_circle = shape_tests::within_circle_shape(views, live, x, y, radius);
        let owner = &w.aoe(me).owner;
        if !reference_validator::shared_validate(owner, Some(live), data.only_own_troops, false, false, true, views, &queries) {
            if in_circle {
                refused.push(live);
            }
            continue;
        }
        let air = entity.view.air;
        if !data.hits_air && air || !data.hits_ground && !air || !in_circle {
            continue;
        }
        let hp = entity.hit_points.as_ref().expect("a candidate's hit points");
        let size = hp.hit_points + hp.shield;
        candidates.push(Candidate { target: live, size });
        if best.is_none() || most < size {
            best = Some(live);
            most = size;
        }
    }
    let asked = queries.asked;
    flush(w, me, &asked);
    Choice { reach: radius, candidates, refused, struck: before, chosen: best }
}

pub fn pull(w: &mut BattleWorld, me: EntityRef, radius: i32, buff: &BuffData) {
    w.aoe_mut(me).asking = Some("pull");
    let a = w.aoe(me);
    let (x, y) = (a.x, a.y);
    let mut pulls = Vec::new();
    for live in w.holder.entities().to_vec() {
        let Some(entity) = w.as_we(live) else {
            continue;
        };
        let views: &BattleWorld = w;
        if !shape_tests::within_circle_shape(views, live, x, y, radius) {
            continue;
        }
        if entity.view.building {
            continue;
        }
        let queries = AreaEffectValidatorQueries::over_world(w, me);
        let accepted = reference_validator::shared_validate(
            &w.aoe(me).owner,
            Some(live),
            false,
            false,
            true,
            false,
            views,
            &queries,
        );
        let asked = queries.asked;
        flush(w, me, &asked);
        if !accepted {
            continue;
        }
        if w.as_ch(live).is_none() || !w.slot(live).base().is_active(MOVEMENT_SLOT) {
            continue;
        }
        let v = &w.we(live).view;
        let (ux, uy) = (v.x, v.y);
        pulls.push(pull_unit(w, live, x - ux, y - uy, buff));
    }
    let rendered = EventValue::List(pulls.iter().map(|p| p.value(w)).collect());
    let (tick, id) = (w.tick(), w.base_id(me));
    w.events.area_pulled(tick, id, rendered);
}

pub fn pull_unit(w: &mut BattleWorld, unit: EntityRef, dx: i32, dy: i32, buff: &BuffData) -> Pull {
    let (air, hovering) = (layer_air(w, unit), layer_hovering(w, unit));
    let c = w.ch_mut(unit);
    let row = c.entity.data.clone();
    let (state, side) = (c.entity.view.state, c.entity.side());
    let movement = &mut c.unit.as_mut().expect("a unit's grid state").movement;
    let before = accumulators(movement);
    buff_push::push(
        movement,
        dx,
        dy,
        buff.attract_percentage,
        buff.lateral_push_percentage,
        buff.push_mass_factor,
        buff.push_speed_factor,
        state,
        row.speed,
        row.jump_height,
        side,
        row.mass,
        air,
        hovering,
    );
    Pull { target: unit, dx, dy, before, after: accumulators(movement) }
}

pub fn accumulators(movement: &MovementState) -> [i32; 5] {
    [
        movement.push_x,
        movement.push_y,
        movement.push_count,
        movement.push_stuck,
        movement.push_unclamped,
    ]
}
