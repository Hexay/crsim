//! A carried push's run on its character: each update pushes and damages, once each, the objects
//! around a point ahead of it.

use crate::battle::action::action_holder;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::battle_action::Action;
use crate::battle::action::damaging_push_back::Columns;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_entity;
use crate::battle::unit::entity_filter_subject::EntityFilterSubject;
use crate::battle::unit::world_entity;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::math::fixed_math;

const SIDE_SCALE: i32 = 10_000;
const ON_LINE_NUDGE: i32 = 10;

#[derive(Clone, Debug, Default)]
pub struct DamagingPushBackRun {
    /// The DamagingPushBack action.
    pub row: ActionRef,
    /// The CharacterEntity the run is on.
    pub unit: EntityRef,
    pub hit_id: i32,
    pub hit: Vec<i32>,
}

fn columns(w: &BattleWorld, row: ActionRef) -> Columns {
    match w.tree(row.tree).get(row.id) {
        Action::DamagingPushBack(a) => a.columns.clone(),
        _ => unreachable!("a DamagingPushBackRun's action is a DamagingPushBack"),
    }
}

impl DamagingPushBackRun {
    pub fn new(w: &mut BattleWorld, row: ActionRef, unit: EntityRef) -> Self {
        DamagingPushBackRun { row, unit, hit_id: w.next_hit_id(), hit: Vec::new() }
    }

    pub fn update(&mut self, w: &mut BattleWorld, _holder: EntityRef, _serial: u32) {
        let columns = columns(w, self.row);
        let view = &w.ch(self.unit).entity.view;
        let (hx, hy, vx, vy) = (view.dir_x, view.dir_y, view.x, view.y);
        let length = fixed_math::isqrt(fixed_math::guarded_sum_of_squares(hx, hy));
        let offset = columns.push_radius_directional_offset;
        let cx = fixed_math::div_or_zero(offset * hx, length) + vx;
        let cy = fixed_math::div_or_zero(offset * hy, length) + vy;
        let objects = w.object_query_at(self.unit, cx, cy, columns.push_back_radius, &columns.game_object_filter);
        let damage = w.ch(self.unit).damage_at_level(columns.push_back_damage);
        let mut noticed = false;
        for object in objects {
            let id = w.base_id(object);
            if self.hit.contains(&id) {
                continue;
            }
            if w.as_ch(object).is_some() {
                let team = w.ch(self.unit).entity.side() & 1;
                let subject = EntityFilterSubject::new(w, world_entity::filter_subject(w, object));
                let matches = columns
                    .push_filter
                    .matches(&subject, team, &w.ch(self.unit).entity.data.name)
                    .unwrap_or_else(|r| std::panic::panic_any(r));
                if matches {
                    let from = columns.push_to_side.then(|| side_point(w, hx, hy, cx, cy, object));
                    character_entity::pushed_by_guard(
                        w,
                        object,
                        from.map_or(cx, |f| f[0]),
                        from.map_or(cy, |f| f[1]),
                        columns.push_back_strength,
                        columns.distance_proportional_push,
                        columns.continuous_push_back,
                    );
                }
            }
            if w.as_ch(object).is_some() && world_entity::untouchable_dash(w, object, true) {
                continue;
            }
            if damage < 1 || w.we(object).hit_points.is_none() {
                continue;
            }
            self.hit.push(id);
            let amount = world_entity::listened_damage(w, self.unit, damage, self.hit_id);
            let (dx, dy) = {
                let (o, u) = (&w.we(object).view, &w.ch(self.unit).entity.view);
                (o.x - u.x, o.y - u.y)
            };
            w.hits.deal_carried_push_damage(Some(self.unit), object, amount, dx, dy, columns.no_counter);
            if !noticed {
                let holder = world_entity::action_holder(w, self.unit);
                action_holder::attack_ended(w, holder);
                noticed = true;
            }
        }
    }
}

pub fn side_point(
    w: &BattleWorld,
    hx: i32,
    hy: i32,
    cx: i32,
    cy: i32,
    object: EntityRef,
) -> [i32; 2] {
    let ox = w.we(object).view.x;
    let oy = w.we(object).view.y;
    let dot = hx * (ox - cx) + hy * (oy - cy);
    let squared = i64::from(hx.wrapping_mul(hx).wrapping_add(hy.wrapping_mul(hy)) as u32);
    let t = if squared == 0 { 0 } else { (i64::from(dot) * i64::from(SIDE_SCALE) / squared) as i32 };
    let mut px = hx * t / SIDE_SCALE + cx;
    let mut py = hy * t / SIDE_SCALE + cy;
    if px == ox && py == oy {
        let half = w.tile_map.width() >> 1;
        px = if ox <= half { ox - ON_LINE_NUDGE } else { ox + ON_LINE_NUDGE };
        py = oy;
    }
    [px, py]
}
