//! Everything one troop needs to be driven by the grid movement and targeting rules: its grid view,
//! the working state of its two components, its state-visit countdowns, its columns and its chain.

use std::collections::BTreeMap;

use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::r#move::movement_config::MovementConfig;
use crate::pathfinding::r#move::movement_state::MovementState;
use crate::pathfinding::r#move::speed_config::SpeedConfig;
use crate::pathfinding::state::state_timers::StateTimers;
use crate::pathfinding::state::state_visit_config::StateVisitConfig;
use crate::pathfinding::target::selection_chain::SelectionChain;
use crate::pathfinding::target::targeting_state::TargetingState;

/// A row change rebuilds it around the same components and chain: replace the config fields.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridUnitState {
    pub entity: EntityRef,
    pub movement: MovementState,
    pub targeting: TargetingState,
    pub timers: StateTimers,
    pub movement_config: MovementConfig,
    pub speed_config: SpeedConfig,
    pub state_config: StateVisitConfig,
    pub selection: SelectionChain,
    /// The troop's own TargetView, which is its entity's handle.
    pub view: EntityRef,
}

/// The grid state of another
/// unit driven by the same rules, None for an entity that is not. No closure impl: the answer
/// borrows from the store, which a closure's return type cannot express.
/// The movement queries read only the two fields `neighbour_fields` answers.
pub trait UnitStates {
    fn unit_state_of(&self, entity: EntityRef) -> Option<&GridUnitState>;

    /// `(movement.avoidance_blend, targeting.special_load_pending)` of `unit_state_of(entity)`.
    fn neighbour_fields(&self, entity: EntityRef) -> Option<(i32, bool)> {
        self.unit_state_of(entity).map(|s| (s.movement.avoidance_blend, s.targeting.special_load_pending))
    }

    /// `(x, y, radius)` of what libg's spatial grid holds beyond the index: deflecting area effects.
    fn grid_extras(&self) -> &[(i32, i32, i32)] {
        &[]
    }
}

impl<T: UnitStates + ?Sized> UnitStates for &T {
    fn unit_state_of(&self, entity: EntityRef) -> Option<&GridUnitState> {
        (**self).unit_state_of(entity)
    }

    fn neighbour_fields(&self, entity: EntityRef) -> Option<(i32, bool)> {
        (**self).neighbour_fields(entity)
    }

    fn grid_extras(&self) -> &[(i32, i32, i32)] {
        (**self).grid_extras()
    }
}

impl UnitStates for BTreeMap<EntityRef, GridUnitState> {
    fn unit_state_of(&self, entity: EntityRef) -> Option<&GridUnitState> {
        self.get(&entity)
    }
}

/// No unit states: every entity answers None.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NoUnitStates;

impl UnitStates for NoUnitStates {
    fn unit_state_of(&self, _entity: EntityRef) -> Option<&GridUnitState> {
        None
    }
}
