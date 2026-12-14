//! The reflect (the Electro Giant's), its reflected hit at the drain
//! and the reach test.

use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};

use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::buff_component;
use crate::battle::unit::world_entity;
use crate::battle::unit::world_events::values::{i, or, os};
use crate::battle::unit::world_observer::EventValue;
use crate::pathfinding::combat::damage_result::DamageResult;
use crate::pathfinding::combat::level_scaling;
use crate::pathfinding::combat::scaling_globals::ScalingGlobals;
use crate::pathfinding::combat::scaling_mode::ScalingMode;
use crate::pathfinding::grid_entities::EntityRef;

use super::{QueuedHit, ReflectedHitDue, REFLECT_SCALE_BASE};

pub fn reflect(
    w: &mut BattleWorld,
    target: EntityRef,
    attacker: Option<EntityRef>,
    hit_points_before: i32,
    result: DamageResult,
    direction_x: i32,
    direction_y: i32,
) {
    if w.we(target).data.reflected_attack_buff.is_none() || !result.landed || hit_points_before < 1 {
        return;
    }
    if w.hits.reflecting {
        crate::refuse!("{} reflects inside another reflect, which is not modelled", w.we(target).name());
    }
    w.hits.reflecting = true;
    // The flag resets even on a refusal: a refusal caught by a catch-and-continue site leaves it clear.
    let outcome = catch_unwind(AssertUnwindSafe(|| reflect_hit(w, target, attacker, direction_x, direction_y)));
    w.hits.reflecting = false;
    if let Err(payload) = outcome {
        resume_unwind(payload);
    }
}

pub fn reflect_hit(
    w: &mut BattleWorld,
    target: EntityRef,
    attacker: Option<EntityRef>,
    direction_x: i32,
    direction_y: i32,
) {
    let row = w.we(target).data.clone();
    let hit_speed = w.we(target).buffs.hit_speed(REFLECT_SCALE_BASE);
    let mut source = None;
    if let Some(a) = attacker {
        if w.as_we(a).is_some() {
            source = Some(a);
        } else if let Some(projectile) = w.as_proj(a) {
            source = projectile.root;
        }
    }
    let struck = match source.and_then(|s| w.as_ch(s)).and_then(|rider| rider.parent) {
        Some(parent) => Some(parent),
        None => source,
    };
    let refused = hit_speed < 1
        || source.is_none()
        || attacker.and_then(|a| w.as_proj(a)).is_some_and(|p| p.data.ignore_reflected_attack)
        || world_entity::untouchable_dash(w, struck.expect("a source's struck"), true)
        || (w.we(struck.expect("a source's struck")).side() & 1) == (w.we(target).side() & 1)
        || !within_reflect(w, target, struck.expect("a source's struck"), row.reflected_attack_radius);
    if refused {
        let none = reflection(w, target, attacker, source, struck, hit_speed, None, 0, 0, 0, 0, 0);
        w.events.reflected(w.tick, none);
        return;
    }
    let struck = struck.expect("a source's struck");
    if w.we(struck).data.reflected_attack_buff.is_some() {
        crate::refuse!(
            "{} strikes back at {}, which reflects too, not modelled",
            w.we(target).name(),
            w.we(struck).name()
        );
    }
    let level = w.we(target).packed_level;
    let buff_name = row.reflected_attack_buff.clone().expect("a reflected-attack buff");
    let buff = w.buff_data(&buff_name);
    let side = w.we(target).side();
    buff_component::apply(w, struck, buff, row.reflected_attack_buff_duration_ms, level, Some(target), side);
    // The once-per-attack key is the struck one's, after the swap to the parent: a rider's shots
    // all count as its parent's current attack. Native-derived: 17.456 keys the rider's own attack
    // (gg3/gg5, GR12000/GR14000/GRE).
    let keyed = if w.hits.reflect_keys_rider {
        source.expect("a reflect's source")
    } else {
        struck
    };
    if w.we(struck).hit_points.is_none() || !world_entity::reflect_once(w, target, keyed) {
        let event = reflection(
            w,
            target,
            attacker,
            source,
            Some(struck),
            hit_speed,
            Some(&buff_name),
            row.reflected_attack_buff_duration_ms,
            level,
            0,
            0,
            0,
        );
        w.events.reflected(w.tick, event);
        return;
    }
    let base = if w.we(struck).target_view.crown_tower_target {
        row.reflect_attack_crown_tower_damage
    } else {
        row.reflected_attack_damage
    };
    let damage = level_scaling::scale(
        &ScalingGlobals::standard(),
        base,
        level,
        ScalingMode::CardDamage,
        Some(&row.rarity),
    );
    // The reflected damage is a hit of its own, put at the end of the damage queue: the drain
    // deals it after every hit queued before it, those of this tick still waiting among them.
    w.hits.queued_hits.push(QueuedHit::Reflected(ReflectedHitDue {
        reflecting: target,
        attacker: attacker.expect("a reflect's attacker"),
        source: source.expect("a reflect's source"),
        struck,
        hit_speed,
        level,
        damage,
        direction_x,
        direction_y,
    }));
}

pub fn reflected_hit_now(w: &mut BattleWorld, due: ReflectedHitDue) {
    let target = due.reflecting;
    let struck = due.struck;
    let row = w.we(target).data.clone();
    let before = hit_points_of_present(w, struck);
    let hit = world_entity::take_reflected_damage(w, struck, target, due.damage, due.direction_x, due.direction_y);
    if hit.accepted {
        crate::battle::action::counter::reactions_heard(w, struck, Some(target));
    }
    let (target_id, struck_id) = (w.base_id(target), w.base_id(struck));
    w.events.reflected_hit(w.tick, target_id, struck_id, due.damage, &hit);
    let after = hit_points_of_present(w, struck);
    let event = reflection(
        w,
        target,
        Some(due.attacker),
        Some(due.source),
        Some(struck),
        due.hit_speed,
        row.reflected_attack_buff.as_deref(),
        row.reflected_attack_buff_duration_ms,
        due.level,
        due.damage,
        before,
        after,
    );
    w.events.reflected(w.tick, event);
    if hit.died {
        world_entity::die(w, struck, Some(target));
    }
}

/// The entity's hit points, read without a presence test: an absent component panics.
pub(super) fn hit_points_of_present(w: &BattleWorld, entity: EntityRef) -> i32 {
    w.we(entity).hit_points.as_ref().expect("an entity with hit points").hit_points
}

pub fn within_reflect(w: &BattleWorld, target: EntityRef, struck: EntityRef, radius: i32) -> bool {
    let (t, s) = (w.we(target), w.we(struck));
    let dx = t.view.x - s.view.x;
    let dy = t.view.y - s.view.y;
    let reach = radius + t.data.collision_radius + s.data.collision_radius;
    let squared = dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy));
    (squared as u32) < (reach.wrapping_mul(reach) as u32)
}

/// A `Reflection` record as the event log renders it. `Reflection::struck` is not
/// optional, but the `none` reflection carries no struck when the attacker gives no source.
#[allow(clippy::too_many_arguments)]
fn reflection(
    w: &BattleWorld,
    target: EntityRef,
    attacker: Option<EntityRef>,
    source: Option<EntityRef>,
    struck: Option<EntityRef>,
    hit_speed: i32,
    buff: Option<&str>,
    buff_time_ms: i32,
    buff_level: i32,
    damage: i32,
    hit_points_before: i32,
    hit_points_after: i32,
) -> EventValue {
    let id = |e: Option<EntityRef>| or(e.map(|e| w.base_id(e)));
    EventValue::obj(vec![
        ("target", id(Some(target))),
        ("attacker", id(attacker)),
        ("source", id(source)),
        ("struck", id(struck)),
        ("hitSpeed", i(hit_speed)),
        ("buff", os(buff)),
        ("buffTimeMs", i(buff_time_ms)),
        ("buffLevel", i(buff_level)),
        ("damage", i(damage)),
        ("hitPointsBefore", i(hit_points_before)),
        ("hitPointsAfter", i(hit_points_after)),
    ])
}
