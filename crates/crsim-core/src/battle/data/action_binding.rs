//! What an action row needs from the entity it is built for: its expressions compiled for that
//! entity, the keys of the variables it writes, the entity's tag word, its spawn rate and what its
//! buffs make of a hit speed step.

use super::failure::Built;
use crate::battle::action::functions::{IntSupplier, IntUnaryOperator, LongSupplier};

pub trait ActionBinding {
    /// An expression of the row, compiled for the entity; a binding may refuse what it cannot
    /// compile (RandOnlyBinding).
    fn expression(&self, text: &str) -> Built<IntSupplier>;

    /// The key of a variable the battle declares; an IllegalArgument failure for any other name.
    fn variable_key(&self, name: &str) -> Built<i32>;

    fn tags(&self) -> LongSupplier;

    /// 100 for an entity without buffs (the default).
    fn spawn_rate(&self) -> IntSupplier {
        IntSupplier::Const(100)
    }

    /// The step itself for an entity without buffs (the default, identity).
    fn hit_speed(&self) -> IntUnaryOperator {
        IntUnaryOperator::Identity
    }
}
