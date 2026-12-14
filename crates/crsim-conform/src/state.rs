//! The `state` stream: one entity's internals after a step. Each renderer lists exactly the fields
//! the trace format fixes for its entity class, and a nested object at the trace's fixed depth.
//! Keys are sorted at write time (`sink`).
//! Split: state/entity.rs holds the `self` beans per entity class, state/sections.rs the
//! world/unit/actions sections, state/components.rs the grid view and component beans.

mod components;
mod entity;
mod sections;

use std::collections::HashMap;

use serde_json::{Value, json};

use crsim_core::battle::action::action_ref::ActionRef;
use crsim_core::battle::unit::battle_world::{BattleWorld, Slot};
use crsim_core::pathfinding::grid_entities::EntityRef;

/// An object from `"key" => value` pairs, each value through `Value::from`.
macro_rules! obj {
    ($($k:literal => $v:expr),* $(,)?) => {{
        #[allow(unused_mut)]
        let mut m = serde_json::Map::new();
        $(m.insert($k.to_owned(), serde_json::Value::from($v));)*
        serde_json::Value::Object(m)
    }};
}
pub(crate) use obj;

/// Renders the state stream; keeps each action's class name once looked up.
#[derive(Default)]
pub struct EntityStates {
    classes: HashMap<ActionRef, String>,
}

impl EntityStates {
    /// Every holder entity, in the holder's order.
    pub fn entities(&mut self, w: &mut BattleWorld) -> Value {
        let list = w.holder.entities().to_vec();
        Value::Array(list.into_iter().map(|e| self.of(w, e)).collect())
    }

    /// One entity's state line.
    pub fn of(&mut self, w: &mut BattleWorld, e: EntityRef) -> Value {
        let own = entity::bean(w, e);
        let mut out = obj! {
            "id" => w.base_id(e),
            "cls" => w.slot(e).class_name(),
            "self" => own,
        };
        let fields = out.as_object_mut().expect("an object");
        if let Slot::Tower(_) | Slot::Character(_) = w.slot(e) {
            let world = sections::world(w, e);
            let we = w.we(e);
            fields.insert("view".into(), components::grid_entity(&we.view));
            fields.insert("hp".into(), we.hit_points.as_ref().map_or(Value::Null, components::hit_points));
            let actions = sections::actions(w, we.made_action_holder(), &mut self.classes);
            fields.insert("actions".into(), actions);
            fields.insert("world".into(), world);
        }
        if let Slot::Character(_) = w.slot(e) {
            fields.insert("unit".into(), sections::character(w, e));
        }
        out
    }
}

/// A nested entity, grid entity or target view: `{"ref": id}`.
pub(crate) fn r(w: &BattleWorld, e: EntityRef) -> Value {
    json!({ "ref": w.base_id(e) })
}

pub(crate) fn opt_ref(w: &BattleWorld, e: Option<EntityRef>) -> Value {
    e.map_or(Value::Null, |e| r(w, e))
}

pub(crate) fn refs(w: &BattleWorld, list: &[EntityRef]) -> Value {
    Value::Array(list.iter().map(|&e| r(w, e)).collect())
}
