//! The chain paired with the index and the world: `SelectionChain` as `SelectionQueries`,
//! `MultiTargetLookup.Queries` and `TargetingQueries`. It is also the arena, forwarding to the world.

use super::{SelectionChain, SelectionChainHost};
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::grid_entity::GridEntity;
use crate::pathfinding::index::spatial_index::SpatialIndex;
use crate::pathfinding::index::spatial_query::SpatialQuery;
use crate::pathfinding::r#move::movement_state::MovementState;
use crate::pathfinding::target::candidate_selector;
use crate::pathfinding::target::default_target_selection;
use crate::pathfinding::target::multi_target_lookup;
use crate::pathfinding::target::reference_validator;
use crate::pathfinding::target::selection_queries::SelectionQueries;
use crate::pathfinding::target::target_view::{TargetView, TargetViews};
use crate::pathfinding::target::targeting_outcome::TargetingOutcome;
use crate::pathfinding::target::targeting_queries::TargetingQueries;
use crate::pathfinding::target::targeting_state::TargetingState;

pub struct SelectionChainQueries<'a, W: SelectionChainHost> {
    pub chain: &'a mut SelectionChain,
    pub index: &'a SpatialIndex,
    pub world: &'a mut W,
}

impl<W: SelectionChainHost> SelectionChainQueries<'_, W> {
    /// The default target from `seed` (`SelectionChain::seed_for`).
    fn default_target_seeded(&self, t: &TargetingState, seed: Option<EntityRef>) -> Option<EntityRef> {
        let owner = self.world.grid(t.owner);
        let chain = &*self.chain;
        default_target_selection::select_default_target(
            owner.x,
            owner.y,
            owner.lane,
            owner.delay,
            chain.arena_height_cells,
            seed,
            &chain.registered_towers,
            &chain.default_selection_rules,
            &chain.default_selection_queries,
            &*self.world,
            &mut |candidate| self.validate(t, Some(candidate), reference_validator::MODE_TAKE),
        )
    }

    /// The registered views of what a query found, in its order; the list goes back to the index.
    /// The answer is a spare list, which `release_candidates` takes back.
    fn views(&mut self, found: Option<&[EntityRef]>) -> Vec<EntityRef> {
        let mut result = self.chain.spare.take();
        let Some(found) = found else {
            return result;
        };
        for &entity in found {
            if let Some(view) = self.chain.view(entity) {
                result.push(view);
            }
        }
        self.index.release(Some(found));
        result
    }

    /// `views(index.query(query))` with the query answered into a spare list.
    fn query_views(&mut self, query: SpatialQuery) -> Vec<EntityRef> {
        let mut found = self.chain.spare.take();
        let lent = self.index.query_into(&*self.world, query, &mut found);
        let result = self.views(lent.then_some(&found));
        self.chain.spare.give(found);
        result
    }
}

impl<W: SelectionChainHost> GridEntities for SelectionChainQueries<'_, W> {
    fn grid(&self, entity: EntityRef) -> &GridEntity {
        self.world.grid(entity)
    }

    fn grid_mut(&mut self, entity: EntityRef) -> &mut GridEntity {
        self.world.grid_mut(entity)
    }

    fn beside_building_answer(&self, entity: EntityRef) -> bool {
        self.world.beside_building_answer(entity)
    }
}

impl<W: SelectionChainHost> TargetViews for SelectionChainQueries<'_, W> {
    fn view(&self, entity: EntityRef) -> &TargetView {
        self.world.view(entity)
    }

    fn view_mut(&mut self, entity: EntityRef) -> &mut TargetView {
        self.world.view_mut(entity)
    }

    fn accepts_host(&self, entity: EntityRef, asker: Option<EntityRef>, area_query: bool) -> bool {
        self.world.accepts_host(entity, asker, area_query)
    }

    fn reference_stored(&mut self, t: &mut TargetingState, reference: Option<EntityRef>) {
        self.world.reference_stored(t, reference);
    }

    fn prepare_route(&mut self, t: &TargetingState) {
        self.world.prepare_route(t);
    }
}

impl<W: SelectionChainHost> SelectionQueries for SelectionChainQueries<'_, W> {
    fn candidates(&mut self, x: i32, y: i32, radius: i32) -> Vec<EntityRef> {
        self.query_views(SpatialQuery::target_candidates(x, y, radius))
    }

    fn all_candidates(&mut self) -> Vec<EntityRef> {
        let found = self.index.list_query(&*self.world, true);
        self.views(found.as_deref())
    }

    fn release_candidates(&mut self, candidates: Vec<EntityRef>) {
        self.chain.spare.give(candidates);
    }

    fn validate(&self, t: &TargetingState, candidate: Option<EntityRef>, mode: i32) -> bool {
        let world = &*self.world;
        reference_validator::validate(t, candidate, mode, world, world.validator_queries())
    }

    fn carries_deprioritizing_buff(&self, candidate: EntityRef) -> bool {
        SelectionChainHost::deprioritizing_buff_carrier(&*self.world, candidate)
    }

    fn default_target(&self, t: &TargetingState) -> Option<EntityRef> {
        self.default_target_seeded(t, self.chain.seed_for(&*self.world))
    }

    fn touchdown_mode(&self) -> bool {
        SelectionChainHost::touchdown_mode(&*self.world)
    }

    fn on_starting_attack(&mut self, t: &mut TargetingState) {
        SelectionChainHost::starting_attack(&mut *self.world, t);
    }
}

impl<W: SelectionChainHost> multi_target_lookup::Queries for SelectionChainQueries<'_, W> {
    fn lookup_candidates(&mut self, x: i32, y: i32, radius: i32) -> Vec<EntityRef> {
        self.query_views(SpatialQuery::multi_target_candidates(x, y, radius))
    }
}

impl<W: SelectionChainHost> TargetingQueries for SelectionChainQueries<'_, W> {
    fn scale_time_step(&self, base_ms: i32) -> i32 {
        SelectionChainHost::time_scaler(&*self.world, base_ms)
    }

    fn attack_timers_held(&self) -> bool {
        SelectionChainHost::attack_timers_held(&*self.world)
    }

    fn has_buff_component(&self) -> bool {
        SelectionChainHost::has_buff_component(&*self.world)
    }

    fn set_state(
        &mut self,
        t: &mut TargetingState,
        movement: Option<&mut MovementState>,
        entity: EntityRef,
        new_state: i32,
    ) {
        SelectionChainHost::state_setter(&mut *self.world, t, movement, entity, new_state);
    }

    fn dash_range_reached(&self, t: &TargetingState, reference: EntityRef) -> bool {
        SelectionChainHost::dasher_in_dash_range(&*self.world, t, reference)
    }

    fn stops_without_target(&self, t: &TargetingState) -> bool {
        SelectionChainHost::stops_without_target(&*self.world, t)
    }

    fn building_keeps_attacking(&self) -> bool {
        self.chain.building_keeps_attacking
    }

    fn next_attack_sequence_step(&self, attack_timer_ms: i32) -> i32 {
        SelectionChainHost::window_walk(&*self.world, attack_timer_ms)
    }

    fn run_selection(
        &mut self,
        t: &mut TargetingState,
        outcome: &mut TargetingOutcome,
    ) -> Option<EntityRef> {
        if self.chain.selection_done {
            return self.chain.selection_result;
        }
        candidate_selector::select(t, false, false, self, outcome);
        self.chain.selection_result = t.reference;
        self.chain.selection_done = true;
        self.chain.selection_result
    }

    fn validate_reference(&self, t: &TargetingState, mode: i32) -> bool {
        SelectionQueries::validate(self, t, t.reference, mode)
    }

    fn hit(
        &mut self,
        t: &mut TargetingState,
        target: Option<EntityRef>,
        sequence_index: i32,
        extra_targets: i32,
        last: bool,
    ) -> bool {
        SelectionChainHost::hit_sink(
            &mut *self.world,
            t,
            target,
            sequence_index,
            extra_targets,
            last,
        )
    }

    /// The single answer for both the visit and the reference setter.
    fn on_starting_attack(&mut self, t: &mut TargetingState) {
        SelectionChainHost::starting_attack(&mut *self.world, t);
    }

    fn turn_toward(&mut self, reference: Option<EntityRef>) {
        SelectionChainHost::turn(&mut *self.world, reference);
    }

    fn start_dash(
        &mut self,
        t: &mut TargetingState,
        movement: Option<&mut MovementState>,
        _target: EntityRef,
        x: i32,
        y: i32,
        radius: i32,
    ) {
        SelectionChainHost::dasher_start_dash(&mut *self.world, t, movement, x, y, radius);
    }

    fn multi_target(&mut self, t: &TargetingState, index: i32, unique: bool) -> Option<EntityRef> {
        if unique {
            std::panic::panic_any(crsim_tables::Refusal::new(
                "a list of unique extra targets is not modelled",
            ));
        }
        multi_target_lookup::lookup(t, index, self)
    }
}
