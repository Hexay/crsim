//! movementQueries and movementChain as one scoped builder the
//! movement visit and the setter's route preparation run inside; `world::unitStateOf` as a
//! snapshot of the neighbours' two read fields.

use std::sync::Arc;

use crate::battle::data::client_17_456;
use crate::battle::r#match::ladder_match;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::world_entity::team;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_movement_queries::GridMovementQueries;
use crate::pathfinding::grid_unit_state::{GridUnitState, UnitStates};
use crate::pathfinding::index::spatial_index::SpatialIndex;
use crate::pathfinding::index_neighbour_query::IndexNeighbourQuery;
use crate::pathfinding::r#move::movement_chain::MovementChain;
use crate::pathfinding::r#move::movement_state::MovementState;

use super::{FOLLOWER_STEP, MovementRequestsHost, TARGETING_SLOT, unit_ref};
use crate::battle::unit::battle_world::Slot;

/// The world's unit states for the passes: each character's live avoidance blend and
/// special-load byte, the only fields they read (no grid state is built).
/// Gotcha: only the entities in `index` are kept, since the avoidance handler asks only about the
/// chain's `IndexNeighbourQuery` answers, which come from that same shared index.
pub struct NeighbourStates {
    values: Vec<(EntityRef, i32, bool)>,
    extras: Vec<(i32, i32, i32)>,
}

impl NeighbourStates {
    /// `own` is the visited unit's movement, held out of its slot; `values` is reused storage.
    fn snapshot(
        w: &BattleWorld,
        me: EntityRef,
        own: &MovementState,
        index: &SpatialIndex,
        mut values: Vec<(EntityRef, i32, bool)>,
    ) -> Self {
        values.clear();
        values.extend(index.entities().iter().filter_map(|&e| match &w.slots[e.index()] {
            Slot::Character(c) => c.unit.as_ref().map(|u| {
                let blend = if e == me { own.avoidance_blend } else { u.movement.avoidance_blend };
                (e, blend, c.entity.targeting.special_load_pending)
            }),
            _ => None,
        }));
        // 17.456: SpatialGrid_insert takes any object with a radius, so a deflecting area is a static grid object.
        let extras = if client_17_456::plays(w.records().tables().version()) {
            w.deflection
                .indexed_deflectors
                .iter()
                .map(|d| {
                    let a = w.aoe(d.deflector);
                    (a.x, a.y, a.deflect_radius())
                })
                .collect()
        } else {
            Vec::new()
        };
        NeighbourStates { values, extras }
    }
}

impl UnitStates for NeighbourStates {
    fn unit_state_of(&self, _entity: EntityRef) -> Option<&GridUnitState> {
        unreachable!("NeighbourStates answers neighbour_fields only")
    }

    fn neighbour_fields(&self, entity: EntityRef) -> Option<(i32, bool)> {
        self.values.iter().find(|v| v.0 == entity).map(|&(_, blend, load)| (blend, load))
    }

    fn grid_extras(&self) -> &[(i32, i32, i32)] {
        &self.extras
    }
}

pub type UnitQueries<'a> = GridMovementQueries<'a, &'a NeighbourStates>;
pub type UnitChain<'a> = MovementChain<'a, IndexNeighbourQuery<'a>, MovementRequestsHost>;

/// Run with `f` over `movement` (held out of
/// its slot). Gotcha: costs and globals are copies and the grid and index are copy-on-write
/// shares, so the requests can reach the world; the queries' targeting is a copy whose only write, the charge strike, is put back.
pub fn with_movement_chain<R>(
    w: &mut BattleWorld,
    me: EntityRef,
    movement: &mut MovementState,
    f: impl FnOnce(&mut BattleWorld, &mut MovementState, &mut UnitQueries<'_>, &mut UnitChain<'_>) -> R,
) -> R {
    let grid = Arc::clone(&w.grid);
    let costs = w.costs;
    let globals = w.movement_globals;
    let index = w.index.share();
    let storage = std::mem::take(&mut w.scratch.neighbours);
    let states = NeighbourStates::snapshot(w, me, movement, &index, storage);
    let unit = unit_ref(w, me);
    let (movement_config, speed_config) = (unit.movement_config.clone(), unit.speed_config);
    let c = w.ch(me);
    let targeting_on = c.entity.base.is_active(TARGETING_SLOT);
    let speed_percents = c.entity.buffs.speed_percents();
    let follower_step = c.entity.buffs.speed(FOLLOWER_STEP);
    let charge_range = c.entity.buffs.override_charge_range();
    let mut targeting = c.entity.targeting.clone();
    let strike = targeting.charge_strike;
    let touchdown = touchdown_goal(w, me);
    let mut buffers = w.scratch.search.take().unwrap_or_default();
    let lists = std::mem::take(&mut w.scratch.neighbour_lists);
    let mut requests = MovementRequestsHost { me };
    let (r, lists) = {
        let mut queries = GridMovementQueries::new(
            &*w,
            me,
            &mut targeting,
            &movement_config,
            &speed_config,
            &grid,
            &costs,
            &mut buffers,
            &states,
            targeting_on,
        )
        .with_buffs(&speed_percents, follower_step, charge_range);
        if let Some((x, row)) = touchdown {
            queries = queries.with_touchdown(x, row);
        }
        let reference = queries.reference();
        let mut chain = MovementChain::new(
            &grid,
            &movement_config,
            &globals,
            reference.as_ref(),
            IndexNeighbourQuery::with_spare(&index, lists),
        )
        .with_requests(&mut requests)
        .without_markers();
        let r = f(w, movement, &mut queries, &mut chain);
        (r, chain.neighbours.into_spare())
    };
    w.scratch.search = Some(buffers);
    w.scratch.neighbour_lists = lists;
    w.scratch.neighbours = states.values;
    if targeting.charge_strike != strike {
        w.ch_mut(me).entity.targeting.charge_strike = targeting.charge_strike;
    }
    r
}

/// Under Touchdown: the unit's x and the row it walks to with no target, past the enemy king.
fn touchdown_goal(w: &mut BattleWorld, me: EntityRef) -> Option<(i32, i32)> {
    Some((w.ch(me).entity.view.x, touchdown_goal_row(w, me)?))
}

/// Under Touchdown: the row the unit's side walks to with no target (libg LogicBattle_touchdownGoalRow 0x100e9a8).
pub(super) fn touchdown_goal_row(w: &mut BattleWorld, me: EntityRef) -> Option<i32> {
    w.ladder.as_ref()?.touchdown()?;
    let side = w.ch(me).entity.view.side;
    let king = w.king_tower(side ^ 1).expect("an enemy king");
    Some(ladder_match::goal_row(team(side), w.we(king).view.y))
}
