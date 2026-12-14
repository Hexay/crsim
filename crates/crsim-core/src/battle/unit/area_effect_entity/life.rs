//! An area effect's target test, life setters, admission and the post-hook.
//! The test's body and the validator are in gate.rs.

use std::cell::RefCell;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::action_owner::name_of;
use crate::battle::unit::area_effect_data::AreaEffectData;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::world_entity::thrown;
use crate::battle::spawn::spawn_host;
use crate::pathfinding::combat::level_scaling;
use crate::pathfinding::combat::scaling_globals::ScalingGlobals;
use crate::pathfinding::combat::scaling_mode::ScalingMode;
use crate::pathfinding::grid_entities::EntityRef;

use super::gate::{accepts_probe, flush, probe};
use super::{AreaEffectEntity, STEP_MS, build_action, circle_hits, circle_shape_hits, filter_hits, shape_hits, spawn, y_direction};

pub fn accepts(w: &mut BattleWorld, me: EntityRef, target: EntityRef) -> bool {
    let asked = RefCell::new(Vec::new());
    let p = probe(w, target).expect("a world entity's view");
    let a = w.aoe(me);
    let accepted = accepts_probe(&a.data, w.records(), target, p, a.asking, &asked);
    flush(w, me, &asked);
    accepted
}

pub fn chains_only_hits(chained_row: &AreaEffectData) -> bool {
    chained_row.spawn_character.is_none()
        && chained_row.projectile.is_none()
        && chained_row.on_starting_action.is_none()
        && chained_row.on_hit_action.is_none()
        && chained_row.on_hit_self_action.is_none()
        && chained_row.on_life_time_end_action.is_none()
        && chained_row.spawn_area_effect_object.is_none()
}

pub fn on_registered(w: &mut BattleWorld, me: EntityRef) {
    let (tick, id) = (w.tick(), w.base_id(me));
    w.events.area_effect_admitted(tick, id);
    if let Some(row) = w.aoe(me).data.on_starting_action.clone() {
        let starting = build_action(w, me, &row);
        action_holder::schedule_caused(w, me, starting, OWN_DELAY, false, Some(me));
    }
}

pub fn released_at_fold(_w: &mut BattleWorld, _me: EntityRef) {}

pub fn run_on_spawned(
    w: &mut BattleWorld,
    me: EntityRef,
    row: &str,
    cause: EntityRef,
    context: Option<ContextRef>,
) {
    run_on_spawned_caused(w, me, row, Some(cause), context);
}

/// with an optional cause (WorldEntity.spawnAreaEffect passes none).
pub fn run_on_spawned_caused(
    w: &mut BattleWorld,
    me: EntityRef,
    row: &str,
    cause: Option<EntityRef>,
    context: Option<ContextRef>,
) {
    let action = build_action(w, me, row);
    action_holder::schedule_with_context(w, me, action, OWN_DELAY, false, cause, context);
}

/// Schedules the row's life-end action on itself, told to the observers first.
fn schedule_life_end(w: &mut BattleWorld, me: EntityRef, row: &str) {
    let ending = build_action(w, me, row);
    let (tick, id, name) = (w.tick(), w.base_id(me), name_of(w, ending));
    w.events.life_time_end_scheduled(tick, id, &name);
    action_holder::schedule_caused(w, me, ending, OWN_DELAY, false, Some(me));
}

pub fn post_hook(w: &mut BattleWorld, me: EntityRef) {
    if let Some(follow) = w.aoe(me).follow {
        let (fx, fy) = (spawn_host::x(w, follow), spawn_host::y(w, follow));
        let a = w.aoe_mut(me);
        a.x = a.follow_offset_x + fx;
        a.y = y_direction(a.side) * a.follow_offset_y + fy;
        a.view.x = a.x;
        a.view.y = a.y;
    }
    let a = w.aoe_mut(me);
    let data = a.data.clone();
    let life = data.life_duration_ms;
    let before = a.countdown;
    // i32 wrapping arithmetic: a killed (countdown -1) LifeDuration 2147483645 dummy wraps (Dummy_Vines_AeO_crazy_1).
    let start = life.wrapping_sub(a.countdown);
    a.countdown -= STEP_MS;
    let end = life.wrapping_sub(a.countdown);
    let speed = data.hit_speed_ms;
    let (hit, bound) = if speed >= 1 {
        ((data.hit_speed_offset_ms + end) / speed, (data.hit_speed_offset_ms + start) / speed)
    } else if speed == 0 {
        (1, if start > 0 { 1 } else { 0 })
    } else {
        (0, 0)
    };
    let hits = if data.filter_hits { i32::from(a.filter_hit_due(start, speed)) } else { hit - bound };
    let radius = a.radius_now(a.lifetime());
    let damage = level_scaling::scale(
        &ScalingGlobals::standard(),
        data.damage,
        a.packed_level,
        ScalingMode::CardDamage,
        Some(&data.rarity),
    );
    let mut dealt = Vec::new();
    let mut i = 0;
    while i < hits && damage >= 1 && !data.filter_hits {
        dealt.push(damage);
        i += 1;
    }
    let after = a.countdown;
    let (tick, id) = (w.tick(), w.base_id(me));
    w.events.area_effect_updated(tick, id, before, after, hits, radius, &dealt);
    if data.spawn_character.is_some() {
        spawn(w, me, start, end, radius);
    }
    if !w.aoe(me).chained
        && let Some(chained) = &data.spawn_area_effect_object
    {
        let chained_row = thrown(w.records().area_effect(chained));
        if !chains_only_hits(&chained_row) {
            w.aoe(me).refuse_clones_spawn(&format!("chains {chained}"));
        }
        let a = w.aoe_mut(me);
        a.chained = true;
        let (x, y, side, level, name) = (a.x, a.y, a.side, a.packed_level, a.name.clone());
        let source = name.as_deref().unwrap_or("null");
        w.create_area_effect(chained, x, y, side, level, None, "chained", source);
    }
    if data.filter_hits {
        filter_hits(w, me, start, speed, radius);
        if w.aoe(me).countdown < 0
            && let Some(row) = &data.on_life_time_end_action
        {
            schedule_life_end(w, me, row);
        }
        return;
    }
    if data.shaped && data.shape_radius >= 1 {
        circle_shape_hits(w, me, hits, damage);
    } else if data.shaped {
        shape_hits(w, me, hits);
    } else if !circle_hits(w, me, hits, radius, damage, speed, hit, bound) {
        return;
    }
    let life_ended = w.aoe(me).countdown < 0;
    if life_ended && let Some(row) = &data.on_life_time_end_action {
        schedule_life_end(w, me, row);
    }
}

impl AreaEffectEntity {
    pub fn asks(&self, me: EntityRef, asker: EntityRef) -> bool {
        asker == me
    }

    pub fn set_name(&mut self, name: String) {
        self.view.name = name.clone();
        self.name = Some(name);
    }

    pub fn end(&mut self) {
        self.countdown = -1;
    }

    pub fn mark_clone(&mut self) {
        self.clone = true;
    }

    pub fn refuse_clones_spawn(&self, what: &str) {
        if self.clone {
            crate::refuse!(
                "the area effect {} of a clone {what}, which is not modelled",
                self.name.as_deref().unwrap_or("null")
            );
        }
    }

    pub fn zero_countdown(&mut self) {
        self.countdown = 0;
    }

    pub fn override_lifetime(&mut self, lifetime_ms: i32) {
        self.lifetime_override = lifetime_ms;
        self.countdown = lifetime_ms;
    }

    pub fn radius(&self) -> i32 {
        self.radius_now(self.lifetime())
    }

    pub fn lifetime(&self) -> i32 {
        if self.lifetime_override >= 0 { self.lifetime_override } else { self.data.life_duration_ms }
    }
}
