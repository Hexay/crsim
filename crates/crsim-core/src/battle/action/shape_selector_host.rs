//! What a shape selector's run reads and does through its owner: the clock, the circle's query,
//! the scores, the schedules and the observer calls. Free fns over the host's handle; each
//! matches the host's slot (a character or an area effect, both a WorldShapeSelectorHost).

use super::action_context::ContextRef;
use super::action_ref::ActionRef;
use super::shape_selector::Step;
use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::unit::area_effect_entity::AreaEffectShapeSelectorHost;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::battle::unit::character_entity as ch;
use crate::battle::unit::world_events::values::{b, ints};
use crate::battle::unit::world_observer::EventValue;
use crate::battle::unit::world_shape_selector_host::WorldShapeSelectorHost;
use crate::pathfinding::grid_entities::EntityRef;

fn world(w: &mut BattleWorld, host: EntityRef) -> WorldShapeSelectorHost<'_> {
    WorldShapeSelectorHost { w, owner: host }
}

fn area(w: &mut BattleWorld, host: EntityRef) -> AreaEffectShapeSelectorHost<'_> {
    AreaEffectShapeSelectorHost { w, me: host }
}

fn is_area(w: &BattleWorld, host: EntityRef) -> bool {
    matches!(w.slot(host), Slot::AreaEffect(_))
}

pub fn tick(w: &mut BattleWorld, host: EntityRef) -> i32 {
    world(w, host).tick()
}

pub fn collect(w: &mut BattleWorld, host: EntityRef, radius: i32, filter: &GameObjectFilter) -> Vec<i32> {
    world(w, host).collect(radius, filter)
}

pub fn score(w: &mut BattleWorld, host: EntityRef, id: i32, mode: i32) -> i32 {
    world(w, host).score(id, mode)
}

pub fn holder(w: &mut BattleWorld, host: EntityRef, id: i32) -> EntityRef {
    world(w, host).holder(id)
}

pub fn schedule(
    w: &mut BattleWorld,
    host: EntityRef,
    target_id: i32,
    action: &str,
    cause: Option<EntityRef>,
    context: Option<ContextRef>,
) {
    world(w, host).schedule(target_id, action, cause, context);
}

pub fn owner_tags(w: &BattleWorld, host: EntityRef) -> i64 {
    match w.slot(host) {
        Slot::Character(_) => ch::shape_owner_tags(w, host),
        _ => crate::refuse!("a shape selector's pause tags on this owner"),
    }
}

pub fn owner_side(w: &BattleWorld, host: EntityRef) -> i32 {
    match w.slot(host) {
        Slot::Character(_) => ch::shape_owner_side(w, host),
        _ => crate::refuse!("a shape selector's side action on this owner"),
    }
}

pub fn owner_x(w: &mut BattleWorld, host: EntityRef) -> i32 {
    if is_area(w, host) { area(w, host).owner_x() } else { ch::shape_owner_x(w, host) }
}

pub fn owner_y(w: &mut BattleWorld, host: EntityRef) -> i32 {
    if is_area(w, host) { area(w, host).owner_y() } else { ch::shape_owner_y(w, host) }
}

pub fn x(w: &mut BattleWorld, host: EntityRef, id: i32) -> i32 {
    world(w, host).x(id)
}

pub fn y(w: &mut BattleWorld, host: EntityRef, id: i32) -> i32 {
    world(w, host).y(id)
}

/// (AreaEffectEntity:1716, CharacterEntity:5345)
pub fn schedule_on_owner(
    w: &mut BattleWorld,
    host: EntityRef,
    action: &str,
    cause: Option<EntityRef>,
    context: Option<ContextRef>,
) {
    if is_area(w, host) {
        area(w, host).schedule_on_owner(action, cause, context);
    } else {
        ch::shape_schedule_on_owner(w, host, action, cause, context);
    }
}

/// (AreaEffectEntity:1722; a character keeps the empty default)
pub fn selector_started(w: &mut BattleWorld, host: EntityRef, action: ActionRef, phase: i32, due: &[i32]) {
    if is_area(w, host) {
        area(w, host).selector_started(action, phase, due);
    }
}

/// (AreaEffectEntity:1727; a character keeps the empty default)
pub fn selector_stepped(w: &mut BattleWorld, host: EntityRef, action: ActionRef, step: &Step) {
    if is_area(w, host) {
        area(w, host).selector_stepped(action, step_value(step));
    }
}

/// `ShapeSelector.Step` as the event log renders the record (its `int[]` pairs as arrays).
fn step_value(step: &Step) -> EventValue {
    let pairs = |p: &[[i32; 2]]| EventValue::List(p.iter().map(|x| ints(x)).collect());
    EventValue::obj(vec![
        ("found", ints(&step.found)),
        ("scores", pairs(&step.scores)),
        ("chosen", pairs(&step.chosen)),
        ("none", ints(&step.none)),
        ("empty", b(step.empty)),
        ("finished", b(step.finished)),
        ("dueBefore", ints(&step.due_before)),
        ("hitBefore", ints(&step.hit_before)),
        ("hit", ints(&step.hit)),
    ])
}
