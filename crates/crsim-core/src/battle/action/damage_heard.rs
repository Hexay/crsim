//! A hit as its entity's damage entry hears it: the amount a run may change, and the hit's flags
//! and source.

use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DamageHeard {
    pub amount: i32,
    pub reflected: bool,
    pub no_counter: bool,
    /// The `SpawnHost` the hit came from, or None.
    pub source: Option<EntityRef>,
}

impl DamageHeard {
    pub fn new(amount: i32, reflected: bool, source: Option<EntityRef>) -> Self {
        DamageHeard::with_counter(amount, reflected, false, source)
    }

    pub fn with_counter(amount: i32, reflected: bool, no_counter: bool, source: Option<EntityRef>) -> Self {
        DamageHeard {
            amount,
            reflected,
            no_counter,
            source,
        }
    }
}
