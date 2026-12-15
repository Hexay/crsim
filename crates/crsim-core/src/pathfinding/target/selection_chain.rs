//! One unit's selection chain: the registered views, the opposing towers, the seed, the per-tick
//! selection cache and the outcome. The index, the unit's state and the owner's hooks are paired
//! at call time: `SelectionChainQueries` borrows the chain, the index and the world
//! (`SelectionChainHost`, whose methods are the hooks with their defaults).
//! split: selection_chain/queries.rs holds the adaptor's SelectionQueries, multi-target and
//! TargetingQueries answers.

mod queries;
mod spare;

pub use queries::SelectionChainQueries;
use spare::SpareLists;

use std::collections::BTreeSet;

use super::default_selection_queries::DefaultSelectionQueries;
use super::default_target_selection::Rules;
use super::selection_queries::SelectionQueries;
use super::target_view::TargetViews;
use super::targeting_outcome::TargetingOutcome;
use super::targeting_queries::TargetingQueries;
use super::targeting_state::TargetingState;
use super::targeting_visit;
use super::validator_queries::{StandardValidatorQueries, ValidatorQueries};
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::index::spatial_index::SpatialIndex;
use crate::pathfinding::r#move::movement_state::MovementState;
use crate::pathfinding::state::state_setter::{self, StateSetter};

/// What the chain's owner installs (hit sink, attack timers held, ...); every default is the
/// answer before the owner installs its own. The world implements it.
pub trait SelectionChainHost: TargetViews {
    /// The chain's `ValidatorQueries` (standard 1v1 by default).
    fn validator_queries(&self) -> &impl ValidatorQueries {
        &StandardValidatorQueries
    }

    /// `hitSink`: true when nothing landed.
    fn hit_sink(
        &mut self,
        _t: &mut TargetingState,
        _target: Option<EntityRef>,
        _sequence_index: i32,
        _extra_targets: i32,
        _last: bool,
    ) -> bool {
        false
    }

    fn attack_timers_held(&self) -> bool {
        false
    }

    /// Whether the entity carries a buff component (libg GameObject_buffComp 0x12ba248).
    fn has_buff_component(&self) -> bool {
        false
    }

    /// Touchdown (libg isTouchdown): a unit left without a valid target drops its reference.
    fn touchdown_mode(&self) -> bool {
        false
    }

    fn time_scaler(&self, base_ms: i32) -> i32 {
        base_ms
    }

    fn window_walk(&self, _attack_timer_ms: i32) -> i32 {
        0
    }

    fn deprioritizing_buff_carrier(&self, _candidate: EntityRef) -> bool {
        false
    }

    /// `stateSetter.setState(entity, newState)`: the bare interrupt guard by default.
    fn state_setter(
        &mut self,
        _t: &mut TargetingState,
        _movement: Option<&mut MovementState>,
        entity: EntityRef,
        new_state: i32,
    ) {
        state_setter::guarded().set_state(self, entity, new_state);
    }

    fn stops_without_target(&self, _t: &TargetingState) -> bool {
        false
    }

    /// `startingAttack`, asked by both the visit and the reference setter.
    fn starting_attack(&mut self, _t: &mut TargetingState) {}

    fn turn(&mut self, _reference: Option<EntityRef>) {}

    /// Whether a dasher exists and has `reference` in dash range.
    fn dasher_in_dash_range(&self, _t: &TargetingState, _reference: EntityRef) -> bool {
        false
    }

    /// Starts the dasher's dash at (x, y) within `radius`, when there is a dasher.
    fn dasher_start_dash(
        &mut self,
        _t: &mut TargetingState,
        _movement: Option<&mut MovementState>,
        _x: i32,
        _y: i32,
        _radius: i32,
    ) {
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectionChain {
    pub arena_height_cells: i32,
    pub default_selection_queries: DefaultSelectionQueries,
    pub default_selection_rules: Rules,
    views: BTreeSet<EntityRef>,
    /// The opposing side's registered towers, in placement order, king included.
    pub registered_towers: Vec<EntityRef>,
    /// The opposing king, which seeds the default selection.
    pub seed: Option<EntityRef>,
    /// The 2v2 opposing team's second king (`seed_for`).
    pub partner_seed: Option<EntityRef>,
    pub building_keeps_attacking: bool,
    pub outcome: TargetingOutcome,
    selection_done: bool,
    selection_result: Option<EntityRef>,
    spare: SpareLists,
}

impl SelectionChain {
    /// A chain with the standard game's answers.
    pub fn new(arena_height_cells: i32) -> Self {
        SelectionChain::with_rules(
            arena_height_cells,
            DefaultSelectionQueries::standard_1v1(),
            Rules::standard(),
        )
    }

    /// The full constructor; its `ValidatorQueries` is `SelectionChainHost::validator_queries`.
    pub fn with_rules(
        arena_height_cells: i32,
        default_selection_queries: DefaultSelectionQueries,
        default_selection_rules: Rules,
    ) -> Self {
        SelectionChain {
            arena_height_cells,
            default_selection_queries,
            default_selection_rules,
            views: BTreeSet::new(),
            registered_towers: Vec::new(),
            seed: None,
            partner_seed: None,
            building_keeps_attacking: false,
            outcome: TargetingOutcome::default(),
            selection_done: false,
            selection_result: None,
            spare: SpareLists::default(),
        }
    }

    pub fn register(&mut self, view: EntityRef) {
        self.views.insert(view);
    }

    pub fn register_tower(&mut self, tower: EntityRef) {
        self.register(tower);
        self.registered_towers.push(tower);
    }

    // Native-derived.
    /// The king seeding the default selection: in 2v2 always the opposing team's partner king
    /// (side 2 or 3) while it stands, and none once the pool has fallen. Routing to it resolves the
    /// 194047 t2583, 200230 t2680 and 202627 t751 route diffs; 123411's t891 SpearGoblin and t1678
    /// side-0 Archers take partner king 5000006.
    pub fn seed_for(&self, w: &impl GridEntities) -> Option<EntityRef> {
        let (Some(seed), Some(partner)) = (self.seed, self.partner_seed) else {
            return self.seed.or(self.partner_seed);
        };
        // Gotcha: chosen by side, not registration order (partner_seed is just the second king present).
        let king = if w.grid(partner).side > w.grid(seed).side { partner } else { seed };
        // A dead seed would outscore the live princess: 20261129-025511@1172's GoblinBrawler takes 5000001.
        w.grid(king).alive.then_some(king)
    }

    /// The registered view of an entity, or None.
    pub fn view(&self, entity: EntityRef) -> Option<EntityRef> {
        self.views.get(&entity).copied()
    }

    /// The reference is cleared directly, not through the setter.
    pub fn unregister(&mut self, t: &mut TargetingState, entity: EntityRef) {
        if !self.views.remove(&entity) {
            return;
        }
        if let Some(i) = self
            .registered_towers
            .iter()
            .position(|&tower| tower == entity)
        {
            self.registered_towers.remove(i);
        }
        if self.seed == Some(entity) {
            self.seed = None;
        }
        if self.partner_seed == Some(entity) {
            self.partner_seed = None;
        }
        if t.reference == Some(entity) {
            t.reference = None;
        }
    }

    pub fn begin_tick(&mut self) {
        self.selection_done = false;
        self.selection_result = None;
        self.outcome.clear();
    }

    pub fn queries<'a, W: SelectionChainHost>(
        &'a mut self,
        index: &'a SpatialIndex,
        world: &'a mut W,
    ) -> SelectionChainQueries<'a, W> {
        SelectionChainQueries {
            chain: self,
            index,
            world,
        }
    }

    /// `chain.runSelection()`, with the chain's own outcome.
    pub fn run_selection<W: SelectionChainHost>(
        &mut self,
        t: &mut TargetingState,
        index: &SpatialIndex,
        world: &mut W,
    ) -> Option<EntityRef> {
        let mut outcome = std::mem::take(&mut self.outcome);
        let result =
            TargetingQueries::run_selection(&mut self.queries(index, world), t, &mut outcome);
        self.outcome = outcome;
        result
    }

    /// `chain.defaultTarget()`.
    pub fn default_target<W: SelectionChainHost>(
        &mut self,
        t: &TargetingState,
        index: &SpatialIndex,
        world: &mut W,
    ) -> Option<EntityRef> {
        SelectionQueries::default_target(&self.queries(index, world), t)
    }

    /// `chain.multiTarget(index, unique)`.
    pub fn multi_target<W: SelectionChainHost>(
        &mut self,
        t: &TargetingState,
        target_index: i32,
        unique: bool,
        index: &SpatialIndex,
        world: &mut W,
    ) -> Option<EntityRef> {
        TargetingQueries::multi_target(&mut self.queries(index, world), t, target_index, unique)
    }

    /// The targeting visit over this chain, fed its own outcome.
    pub fn visit<W: SelectionChainHost>(
        &mut self,
        t: &mut TargetingState,
        e: EntityRef,
        movement: Option<&mut MovementState>,
        index: &SpatialIndex,
        world: &mut W,
    ) {
        let mut outcome = std::mem::take(&mut self.outcome);
        targeting_visit::targeting_visit(
            t,
            e,
            movement,
            &mut self.queries(index, world),
            &mut outcome,
        );
        self.outcome = outcome;
    }
}
