//! An area effect's circle hits and the two shapes' hits (split from
//! hits.rs).

use crate::battle::action::action_ref::TreeId;
use crate::battle::action::damage_type::DamageType;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_entity;
use crate::battle::unit::hit_queue;
use crate::battle::unit::world_entity::thrown;
use crate::pathfinding::grid_entities::EntityRef;

use super::hits::{ids, row_filter, schedule_on_hit};
use super::{binding, half, hit, launch, on_hit_actions, pull};

#[allow(clippy::too_many_arguments)]
pub fn circle_hits(
    w: &mut BattleWorld,
    me: EntityRef,
    hits: i32,
    radius: i32,
    damage: i32,
    speed: i32,
    hit_count: i32,
    bound: i32,
) -> bool {
    let data = w.aoe(me).data.clone();
    if data.on_hit_action.is_some() && hits >= 1 {
        on_hit_actions(w, me, radius, hits);
    }
    for _ in 0..hits {
        if damage >= 1 {
            hit(w, me, radius, damage);
        }
        if let Some(name) = &data.buff {
            let mut time = data.buff_time_ms;
            if data.cap_buff_time_to_area_effect_time {
                time = time.min(w.aoe(me).countdown + speed);
            }
            let buff = w.buff_data(name);
            if buff.attracts() {
                pull(w, me, radius, &buff);
            }
            if time >= 1 {
                w.area_buff(me, radius, time);
            }
        }
    }
    data.projectile.is_none() || hit_count <= bound || launch(w, me, hit_count, bound, radius)
}

pub fn shape_hits(w: &mut BattleWorld, me: EntityRef, hits: i32) {
    let a = w.aoe(me);
    let data = a.data.clone();
    let (x, y) = (a.x, a.y);
    let filter = row_filter(w, me);
    let listed = w.rectangle_query(me, x, y, half(data.shape_width), half(data.shape_height), &filter);
    let (tick, id, listed_ids) = (w.tick(), w.base_id(me), ids(w, &listed));
    w.events.shape_listed(tick, id, &listed_ids);
    let Some(row) = &data.on_hit_action else {
        return;
    };
    for _ in 0..hits {
        for &target in &listed {
            schedule_on_hit(w, me, target, row, false);
        }
    }
}

/// Gotcha: the damage type's own actions are built into a tree no ActionRef names (DamageType
/// holds bare ActionIds); the hit queue must resolve them.
pub fn circle_shape_hits(w: &mut BattleWorld, me: EntityRef, hits: i32, damage: i32) {
    let a = w.aoe(me);
    let data = a.data.clone();
    let (x, y) = (a.x, a.y);
    let filter = row_filter(w, me);
    let listed = w.shape_query_area(me, data.shape_radius, &filter);
    let (tick, id, listed_ids) = (w.tick(), w.base_id(me), ids(w, &listed));
    w.events.shape_listed(tick, id, &listed_ids);
    let kind: Option<(DamageType, Option<TreeId>)> = if damage >= 1 {
        let rows = w.actions.clone().expect("a world with action rows");
        let built = thrown(rows.damage_type(data.damage_type.as_deref(), &binding(w, me)));
        built.map(|t| {
            let acts = t.value.action_on_source.is_some() || t.value.action_on_target.is_some();
            let tree = if acts { Some(w.adopt_tree(t.tree)) } else { None };
            (t.value, tree)
        })
    } else {
        None
    };
    let tower = ((data.crown_tower_damage_percent.max(-100) + 100) * damage + 99) / 100;
    for _ in 0..hits {
        for &target in &listed {
            if let Some(row) = &data.on_hit_action {
                schedule_on_hit(w, me, target, row, false);
            }
            if damage >= 1 && !hit_queue::dropped_at_push(w, target, false) {
                let amount = if w.we(target).view.crown_tower { tower } else { damage };
                // Gotcha: a row without DamageType would queue no type; the queue takes none.
                let (kind, tree) = kind.clone().expect("a damage type for a damaging shape");
                let pulse = hit_queue::pulse_reduction(w, target);
                w.hits.queue_typed_hit_from_area_in(me, target, kind, tree, amount, pulse);
            }
            if data.pushback >= 1 && w.as_ch(target).is_some() {
                character_entity::pushed_by_area(w, target, x, y, data.pushback);
            }
        }
    }
}
