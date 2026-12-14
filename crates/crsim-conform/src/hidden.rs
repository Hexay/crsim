//! The `hidden` stream: per world entity, internals the `state` stream has no getter for, named
//! after the native field they mirror.

use serde_json::{Value, json};

use crsim_core::battle::unit::battle_world::BattleWorld;
use crsim_core::battle::unit::hit_queue::queued_total;

/// `[{"id", "held", "doom"}]` for every holder entity with a world entity, in the holder's order.
pub fn entities(w: &BattleWorld) -> Value {
    let list = w.holder.entities().to_vec();
    let rows = list.into_iter().filter_map(|e| {
        let we = w.as_we(e)?;
        Some(json!({
            "id": w.base_id(e),
            "held": we.held.map(|h| w.base_id(h)),
            "doom": queued_total(w, e),
        }))
    });
    Value::Array(rows.collect())
}
