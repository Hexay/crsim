//! What an action needs of the entity it runs on. Each method is a free fn over `w` and the
//! owner's handle that dispatches on the owner's class to that class's override (in the class's
//! module), or to the interface default here (`<method>_base`).
//! Split: action_owner/{state,hosts,rows,handovers,abilities,identity,runs,listeners}.rs.
#![allow(unused_variables)] // the interface defaults ignore their arguments

mod abilities;
mod handovers;
mod hosts;
mod identity;
mod listeners;
mod rows;
mod runs;
mod state;

pub use abilities::*;
pub use handovers::*;
pub use hosts::*;
pub use identity::*;
pub use listeners::*;
pub use rows::*;
pub use runs::*;
pub use state::*;

use crate::battle::action::action_ref::ActionRef;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::pathfinding::grid_entities::EntityRef;

/// `ActionOwner.NO_UNIT_ROW`.
pub const NO_UNIT_ROW: i32 = -1;

/// The entity class that answers an owner's ActionOwner calls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnerClass {
    Tower,
    Character,
    Projectile,
    AreaEffect,
    ActionOwner,
}

impl OwnerClass {
    pub fn of(w: &BattleWorld, me: EntityRef) -> Self {
        match &w.slots[me.index()] {
            Slot::Tower(_) => OwnerClass::Tower,
            Slot::Character(_) => OwnerClass::Character,
            Slot::Projectile(_) => OwnerClass::Projectile,
            Slot::AreaEffect(_) => OwnerClass::AreaEffect,
            Slot::ActionOwner(_) => OwnerClass::ActionOwner,
        }
    }

    /// A WorldEntity: a tower or a character.
    pub fn world(self) -> bool {
        matches!(self, OwnerClass::Tower | OwnerClass::Character)
    }
}

/// `action.name()`, for the defaults' refusals.
pub(crate) fn name_of(w: &BattleWorld, action: ActionRef) -> String {
    w.tree(action.tree).get(action.id).name().to_owned()
}

/// Refuses with the action's name followed by `tail`.
pub(crate) fn refuse_named(w: &BattleWorld, action: ActionRef, tail: &str) -> ! {
    crate::refuse!("{}{tail}", name_of(w, action))
}
