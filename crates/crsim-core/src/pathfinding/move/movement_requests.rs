//! What the movement pass asks of the entity's owner as it runs: a state change (applied at once,
//! so the rest of the visit sees it), a completed charge, a dash's landing.
//!
//! Gotcha: `component` is the visit's own movement component, out of its slot for the visit; the
//! owner's state setter works on it as the unit's movement, e.g. entering MOVING prepares its
//! route there and then.

use super::movement_state::MovementState;
use crate::pathfinding::grid_entities::GridEntities;

pub trait MovementRequests<W: GridEntities + ?Sized> {
    fn request_state(&mut self, w: &mut W, component: &mut MovementState, state: i32);

    fn charge_completed(&mut self, _w: &mut W, _component: &mut MovementState) {}

    fn dash_landed(&mut self, _w: &mut W, _component: &mut MovementState) {}
}

/// No requests: the chain only records them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NoRequests;

impl<W: GridEntities + ?Sized> MovementRequests<W> for NoRequests {
    fn request_state(&mut self, _w: &mut W, _component: &mut MovementState, _state: i32) {}
}
