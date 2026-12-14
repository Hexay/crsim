//! How a requested state change is applied: `Direct` applies every request, `Guarded` refuses all
//! but clone setup and the two following states while the deploy countdown runs.

use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::grid_entity_state;
use crate::pathfinding::r#move::movement_state::MovementState;
use crate::pathfinding::state::state_timers::StateTimers;

pub trait StateSetter<W: GridEntities + ?Sized> {
    fn set_state(&mut self, w: &mut W, entity: EntityRef, new_state: i32);

    /// The state visit's request, handing in the timers and movement component it holds out
    /// of the entity: a setter whose host reaches them through `w` overrides this.
    fn set_state_held(
        &mut self,
        w: &mut W,
        entity: EntityRef,
        new_state: i32,
        _timers: &mut StateTimers,
        _movement: Option<&mut MovementState>,
    ) {
        self.set_state(w, entity, new_state)
    }
}

impl<W: GridEntities + ?Sized, F: FnMut(&mut W, EntityRef, i32)> StateSetter<W> for F {
    fn set_state(&mut self, w: &mut W, entity: EntityRef, new_state: i32) {
        self(w, entity, new_state)
    }
}

/// `StateSetter.direct()`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Direct;

impl<W: GridEntities + ?Sized> StateSetter<W> for Direct {
    fn set_state(&mut self, w: &mut W, entity: EntityRef, new_state: i32) {
        w.grid_mut(entity).state = new_state;
    }
}

/// `StateSetter.guarded()`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Guarded;

impl<W: GridEntities + ?Sized> StateSetter<W> for Guarded {
    fn set_state(&mut self, w: &mut W, entity: EntityRef, new_state: i32) {
        let e = w.grid_mut(entity);
        if e.deploy_countdown > 0
            && new_state != grid_entity_state::CLONE_SETUP
            && new_state != grid_entity_state::FOLLOWING_REMOVED
            && new_state != grid_entity_state::FOLLOWING_REMOVED_BUILDING
        {
            return;
        }
        e.state = new_state;
    }
}

pub fn direct() -> Direct {
    Direct
}

pub fn guarded() -> Guarded {
    Guarded
}
