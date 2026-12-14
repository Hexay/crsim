//! The movement pass's answers for one troop's visit, from the routing grid and the troop's own
//! state; the reference point is read once, when the answers are built.
//! split: grid_movement_queries/answers.rs holds the `MovementQueries` impl.
//!
//! Gotcha: `MovementQueries` answers route_request, air, ground, hovering and owner_side without
//! the arena, so those read the owner as it stood when `new` ran (safe: route_request is asked first in a visit, before any state request).

mod answers;

use crate::pathfinding::entity_flags::EntityFlags;
use crate::pathfinding::grid::cell_costs::CellCosts;
use crate::pathfinding::grid::cell_grid::CellGrid;
use crate::pathfinding::grid::route_search::Buffers;
use crate::pathfinding::grid::tile_map::CELL_UNITS;
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::grid_entity::GridEntity;
use crate::pathfinding::r#move::movement_config::MovementConfig;
use crate::pathfinding::r#move::movement_state::MovementState;
use crate::pathfinding::r#move::reference_point::ReferencePoint;
use crate::pathfinding::r#move::speed_config::SpeedConfig;
use crate::pathfinding::r#move::speed_inputs::SpeedInputs;
use crate::pathfinding::target::targeting_state::TargetingState;

/// The owner's fields the arena-less answers read, taken by `new`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct OwnerSnapshot {
    state: i32,
    side: i32,
    air: bool,
    hovers: bool,
}

/// The unit's `movement` component is the visit's own `m`; the search runs in `buffers`, not the
/// grid's, so the chain can hold the grid shared (see `grid_search_service::search_with_buffers`).
#[derive(Debug)]
pub struct GridMovementQueries<'a, S> {
    relocations: Vec<[i32; 4]>,
    owner: EntityRef,
    targeting: &'a mut TargetingState,
    movement_config: &'a MovementConfig,
    speed_config: &'a SpeedConfig,
    grid: &'a CellGrid,
    costs: &'a CellCosts,
    buffers: &'a mut Buffers,
    neighbour_states: S,
    reference: Option<ReferencePoint>,
    targeting_on: bool,
    speed_percents: Vec<i32>,
    follower_step: i32,
    modifier_component: bool,
    charge_range_from_modifiers: i32,
    last_speed_budget: i32,
    snapshot: OwnerSnapshot,
    touchdown_goal: Option<i32>,
}

impl<'a, S> GridMovementQueries<'a, S> {
    /// With `targeting_on` explicit (the plain form passes true).
    #[allow(clippy::too_many_arguments)]
    pub fn new<W: GridEntities + ?Sized>(
        w: &W,
        owner: EntityRef,
        targeting: &'a mut TargetingState,
        movement_config: &'a MovementConfig,
        speed_config: &'a SpeedConfig,
        grid: &'a CellGrid,
        costs: &'a CellCosts,
        buffers: &'a mut Buffers,
        neighbour_states: S,
        targeting_on: bool,
    ) -> Self {
        let target = if targeting_on {
            targeting.reference
        } else {
            None
        };
        let reference = target.map(|t| ReferencePoint {
            x: w.grid(t).x,
            y: w.grid(t).y,
        });
        let e = w.grid(owner);
        let snapshot = OwnerSnapshot {
            state: e.state,
            side: e.side,
            air: e.air,
            hovers: hovers(e, movement_config),
        };
        GridMovementQueries {
            relocations: Vec::new(),
            owner,
            targeting,
            movement_config,
            speed_config,
            grid,
            costs,
            buffers,
            neighbour_states,
            reference,
            targeting_on,
            speed_percents: Vec::new(),
            follower_step: 100,
            modifier_component: false,
            charge_range_from_modifiers: 0,
            last_speed_budget: 0,
            snapshot,
            touchdown_goal: None,
        }
    }

    // Native-derived.
    /// A Touchdown match: the touchdown hooks on, and with no target the unit walks its own column to `goal_row`.
    pub fn with_touchdown(mut self, owner_x: i32, goal_row: i32) -> Self {
        self.touchdown_goal = Some((owner_x / CELL_UNITS) << 16 | goal_row);
        self
    }

    pub fn reference(&self) -> Option<ReferencePoint> {
        self.reference
    }

    pub fn with_buffs(
        mut self,
        speed_percents: &[i32],
        follower_step: i32,
        charge_range: i32,
    ) -> Self {
        self.speed_percents = speed_percents.to_vec();
        self.follower_step = follower_step;
        self.charge_range_from_modifiers = charge_range;
        self.modifier_component = true;
        self
    }

    /// `{x, y, toX, toY}` of every relocation this visit asked for, in order.
    pub fn relocations(&self) -> &[[i32; 4]] {
        &self.relocations
    }

    pub fn last_speed_budget(&self) -> i32 {
        self.last_speed_budget
    }

    /// Read live; the targeting component is said to be there only while it is on.
    fn speed_inputs<W: GridEntities + ?Sized>(&self, w: &W, m: &MovementState) -> SpeedInputs {
        let entity = w.grid(self.owner);
        let targeting = &*self.targeting;
        SpeedInputs {
            flags: entity.flags,
            flag_bits: entity.flag_bits,
            state: entity.state,
            has_targeting_component: self.targeting_on,
            dash_windup: targeting.dash_windup_ms,
            resume_delay_ms: targeting.resume_delay_ms,
            special_load_pending: if targeting.special_load_pending { 1 } else { 0 },
            block_countdown_ms: entity.block_countdown_ms,
            modifier_percents: self.speed_percents.clone(),
            has_movement_component: true,
            charge_progress: m.charge_progress,
        }
    }
}

/// Never while either force tag is in the tag word, else as the row says.
fn hovers(entity: &GridEntity, config: &MovementConfig) -> bool {
    let bits: EntityFlags = entity.flag_bits;
    let forced = bits.force_is_air() | bits.force_is_ground();
    (entity.flags & forced) == 0 && config.hovering
}

/// A sized view of an arena the passes hand unsized, for the helpers that take `&impl GridEntities`.
pub(crate) struct ArenaRef<'w, W: ?Sized>(pub(crate) &'w W);

impl<W: GridEntities + ?Sized> GridEntities for ArenaRef<'_, W> {
    fn grid(&self, entity: EntityRef) -> &GridEntity {
        self.0.grid(entity)
    }

    fn grid_mut(&mut self, _entity: EntityRef) -> &mut GridEntity {
        unreachable!("a shared arena view is only read")
    }

    fn beside_building_answer(&self, entity: EntityRef) -> bool {
        self.0.beside_building_answer(entity)
    }
}
