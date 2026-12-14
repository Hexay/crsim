//! An area effect's filter form hits, the push, the filter projectile and the follow offsets.
//! Split: shapes.rs holds the circle and shape hits.

use std::cmp::Reverse;
use std::sync::Arc;

use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::projectile::projectile_data::ProjectileData;
use crate::battle::projectile::projectile_entity::{self as pe, ProjectileEntity};
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::battle::unit::buff_data::BuffData;
use crate::battle::unit::character_entity;
use crate::battle::unit::hit_queue;
use crate::battle::unit::world_entity::{build_action as build_world_action, thrown};
use crate::battle::unit::world_events::values;
use crate::battle::unit::world_observer::EventValue;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::math::fixed_math;

use super::{AreaEffectData, AreaEffectEntity, STEP_MS, build_action, pull_unit};

/// The records' filter named by `data.filter`; a missing name refuses as an absent row.
pub(super) fn row_filter(w: &BattleWorld, me: EntityRef) -> Arc<GameObjectFilter> {
    let name = w.aoe(me).data.filter.clone();
    thrown(w.records().filter(name.as_deref().unwrap_or("null")))
}

/// The ids of a list of entities, as the observers hear it.
pub(super) fn ids(w: &BattleWorld, list: &[EntityRef]) -> Vec<i32> {
    list.iter().map(|e| w.base_id(*e)).collect()
}

/// The hit action built for `target` and scheduled there, the area effect the cause; told to the
/// observers first when `tell`.
pub(super) fn schedule_on_hit(w: &mut BattleWorld, me: EntityRef, target: EntityRef, row: &str, tell: bool) {
    let action = build_world_action(w, target, row);
    if tell {
        let rendered = values::battle_action(w, action);
        let (tick, id, tid) = (w.tick(), w.base_id(me), w.base_id(target));
        w.events.on_hit_action_scheduled(tick, id, tid, rendered);
    }
    action_holder::schedule_caused(w, target, action, OWN_DELAY, false, Some(me));
}

/// Whether the target is a character whose movement component is on.
fn mover(w: &BattleWorld, target: EntityRef) -> bool {
    w.as_ch(target).is_some()
        && character_entity::movement_on(w, target)
        && !super::waiting::movement_switched_off(w, target)
}

pub fn filter_listed(w: &mut BattleWorld, me: EntityRef, radius: i32) -> Vec<EntityRef> {
    let filter = row_filter(w, me);
    let a = w.aoe(me);
    let data = a.data.clone();
    let (x, y) = (a.x, a.y);
    if data.shaped && data.shape_radius >= 1 {
        return w.shape_query_area(me, data.shape_radius, &filter);
    }
    if data.shaped {
        return w.rectangle_query(me, x, y, half(data.shape_width), half(data.shape_height), &filter);
    }
    w.shape_query_area(me, radius, &filter)
}

/// Gotcha: both sorts must be stable (tie order is observable); keep `sort_by_key`.
pub fn filter_hits(w: &mut BattleWorld, me: EntityRef, start: i32, speed: i32, radius: i32) {
    if !w.aoe(me).filter_hit_due(start, speed) {
        return;
    }
    let mut listed = filter_listed(w, me, radius);
    let a = w.aoe(me);
    let data = a.data.clone();
    let (x, y) = (a.x, a.y);
    listed.sort_by_key(|t| {
        let v = &w.we(*t).view;
        fixed_math::squared_distance(x, y, v.x, v.y)
    });
    if data.hit_biggest_targets {
        listed.sort_by_key(|t| (w.we(*t).hit_points.is_none(), Reverse(size(w, *t))));
    }
    let (tick, id, listed_ids) = (w.tick(), w.base_id(me), ids(w, &listed));
    w.events.shape_listed(tick, id, &listed_ids);
    if data.shaped && data.shape_radius >= 1 {
        w.events.area_effect_filter_hit(tick, id, x, y, data.shape_radius, 0, 0);
    } else if data.shaped {
        w.events.area_effect_filter_hit(tick, id, x, y, 0, half(data.shape_width), half(data.shape_height));
    } else {
        w.events.area_effect_filter_hit(tick, id, x, y, radius, 0, 0);
    }
    let buff = data.buff.as_deref().map(|b| w.buff_data(b));
    let projectile = data.projectile.as_deref().map(|p| thrown(w.records().projectile(p)));
    let mut left = if data.maximum_targets > 0 { data.maximum_targets } else { listed.len() as i32 };
    let mut pulls = Vec::new();
    let mut first = true;
    let mut i = 0;
    let mut pools = Vec::new();
    while i < listed.len() && left > 0 {
        let target = listed[i];
        i += 1;
        // Gotcha: a 2v2 king pair is one target; the second king takes only a damage-free buff.
        if let Some(pool) = w.pool_of(target) {
            if pools.contains(&pool) {
                if let Some(buff) = &buff
                    && BattleWorld::damage_free(buff)
                {
                    apply_buff(w, me, target, buff, &data, speed);
                }
                continue;
            }
            pools.push(pool);
        }
        let target_id = w.base_id(target);
        let mut again = false;
        if data.one_hit_per_target {
            if w.aoe(me).reached.contains(&target_id) {
                if !data.continuous_pushback || !mover(w, target) {
                    continue;
                }
                again = true;
            } else {
                w.aoe_mut(me).reached.push(target_id);
                // The king pair is one target for later pulses too.
                if let Some(mate) = w.pool_mate(target) {
                    let mate_id = w.base_id(mate);
                    w.aoe_mut(me).reached.push(mate_id);
                }
            }
        }
        let moving = mover(w, target);
        let (tx, ty) = (w.we(target).view.x, w.we(target).view.y);
        let dx = x - tx;
        let dy = y - ty;
        if moving {
            push(w, me, target);
        }
        if let Some(buff) = &buff
            && buff.attracts()
            && moving
        {
            pulls.push(pull_unit(w, target, dx, dy, buff));
        }
        if again {
            continue;
        }
        if let Some(typed) = &data.typed_damage
            && !super::waiting::damage_withheld(w, target)
        {
            hit_queue::queue_area_damage(w, me, target, typed.clone());
        }
        if let Some(row) = &data.on_hit_action {
            schedule_on_hit(w, me, target, row, true);
        }
        if let Some(buff) = &buff {
            apply_buff(w, me, target, buff, &data, speed);
            // Gotcha: the pair shares a damage-free buff even when its mate is outside the area (same §1 row).
            if BattleWorld::damage_free(buff)
                && let Some(mate) = w.pool_mate(target)
                && !listed.contains(&mate)
            {
                apply_buff(w, me, mate, buff, &data, speed);
            }
            if let Some(middle) = w.buff_middle(target, buff)
                && !listed.contains(&middle)
            {
                apply_buff(w, me, middle, buff, &data, speed);
            }
        }
        if let Some(projectile) = &projectile
            && data.target_projectiles
        {
            let (px, py) = (w.we(target).view.x, w.we(target).view.y);
            launch_filter_projectile(w, me, projectile, Some(target), px, py);
        }
        if first && let Some(row) = &data.on_hit_self_action {
            let own = build_action(w, me, row);
            action_holder::holder_mut(w, target);
            action_holder::schedule_caused(w, me, own, OWN_DELAY, false, Some(target));
        }
        if data.expire_on_trigger {
            w.aoe_mut(me).countdown = -1;
            break;
        }
        left -= 1;
        first = false;
    }
    if let Some(buff) = &buff
        && buff.attracts()
    {
        let rendered = EventValue::List(pulls.iter().map(|p| p.value(w)).collect());
        let (tick, id) = (w.tick(), w.base_id(me));
        w.events.area_pulled(tick, id, rendered);
    }
    if let Some(projectile) = &projectile
        && !data.target_projectiles
    {
        let a = w.aoe(me);
        let (ax, ay) = (a.x, a.y);
        launch_filter_projectile(w, me, projectile, None, ax, ay);
    }
}

/// filterHits' buff on one target, its time capped to the area's life when the row asks.
fn apply_buff(w: &mut BattleWorld, me: EntityRef, target: EntityRef, buff: &Arc<BuffData>, data: &AreaEffectData, speed: i32) {
    let mut time = data.buff_time_ms;
    if data.cap_buff_time_to_area_effect_time {
        time = time.min(w.aoe(me).countdown + speed);
    }
    if time >= 1 {
        w.filter_buff(me, target, buff, time);
    }
}

pub fn push(w: &mut BattleWorld, me: EntityRef, character: EntityRef) {
    let a = w.aoe(me);
    let d = a.data.clone();
    if d.pushback < 1 {
        return;
    }
    let (x, y) = (a.x, a.y);
    character_entity::pushed_by_area_lifted(
        w,
        character,
        x,
        y,
        d.pushback,
        d.pushback_all,
        d.relative_pushback,
        d.continuous_pushback,
    );
}

pub fn size(w: &BattleWorld, target: EntityRef) -> i32 {
    match &w.we(target).hit_points {
        None => 0,
        Some(hp) => hp.hit_points + hp.shield,
    }
}

pub fn launch_filter_projectile(
    w: &mut BattleWorld,
    me: EntityRef,
    row: &Arc<ProjectileData>,
    target: Option<EntityRef>,
    px: i32,
    py: i32,
) {
    w.aoe(me).refuse_clones_spawn(&format!("launches {}", row.name));
    let a = w.aoe(me);
    let (side, height) = (a.side, a.data.projectile_start_height);
    let made = ProjectileEntity::new(w, row, side);
    let launched = w.push(Slot::Projectile(Box::new(made)));
    pe::launch_from_area(w, launched, me, target, px, py, height, px, py);
    w.launch(launched);
}

pub fn half(size: i32) -> i32 {
    size / 2
}

pub fn y_direction(side: i32) -> i32 {
    if (side & 1) == 0 { 1 } else { -1 }
}

impl AreaEffectEntity {
    pub fn filter_hit_due(&self, start: i32, speed: i32) -> bool {
        let step = start / STEP_MS;
        let offset = self.data.hit_speed_offset_ms / STEP_MS;
        if step == offset {
            return true;
        }
        let every = speed / STEP_MS;
        every >= 1 && step - offset > 0 && (step - offset) % every == 0
    }

    pub fn follow_with_offsets(&mut self, offset_x: i32, offset_y: i32) {
        self.follow_offset_x = offset_x;
        self.follow_offset_y = offset_y;
    }

    pub fn restart_life(&mut self) {
        self.countdown = self.lifetime();
    }

    pub fn cut_life(&mut self, countdown_ms: i32) {
        self.countdown = countdown_ms;
    }
}
