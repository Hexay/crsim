//! Shared fixture for the pathfinding/target unit tests: an arena of entities with one view
//! each, which is also the tests' `SelectionQueries`.
#![allow(dead_code)]

#[path = "../common/mod.rs"]
pub mod common;

use std::cell::RefCell;
use std::sync::OnceLock;

use crsim_core::pathfinding::entity_flags::EntityFlags;
use crsim_core::pathfinding::grid_entities::{EntityRef, GridArena, GridEntities};
use crsim_core::pathfinding::grid_entity::GridEntity;
use crsim_core::pathfinding::target::multi_target_lookup;
use crsim_core::pathfinding::target::reference_validator;
use crsim_core::pathfinding::target::selection_queries::SelectionQueries;
use crsim_core::pathfinding::target::target_view::{TargetView, TargetViews};
use crsim_core::pathfinding::target::targeting_config::TargetingConfig;
use crsim_core::pathfinding::target::targeting_state::TargetingState;
use crsim_core::pathfinding::target::validator_queries::StandardValidatorQueries;
use crsim_tables::battle::data::game_tables::GameTables;
#[allow(unused_imports)]
pub use common::no_tables;

pub mod forward;
pub mod hits;
pub mod visit;

/// The tag bits of the game tables.
pub fn bits() -> &'static EntityFlags {
    static BITS: OnceLock<&'static EntityFlags> = OnceLock::new();
    BITS.get_or_init(|| {
        EntityFlags::of(&GameTables::load(&common::tables_dir()).expect("tables load"))
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Validate {
    /// `ReferenceValidator.validate(owner, candidate, mode, ValidatorQueries.standard1v1())`.
    Standard,
    Always(bool),
}

pub struct World {
    pub arena: GridArena,
    pub views: Vec<TargetView>,
    pub around: Vec<EntityRef>,
    pub default_target: Option<EntityRef>,
    pub validate: Validate,
    pub released: i32,
    pub action_runs: i32,
    pub radii: Vec<i32>,
    /// Acceptance flags `Acceptance::Host` was asked with.
    pub flags_seen: RefCell<Vec<bool>>,
}

impl Default for World {
    fn default() -> Self {
        World {
            arena: GridArena::default(),
            views: Vec::new(),
            around: Vec::new(),
            default_target: None,
            validate: Validate::Standard,
            released: 0,
            action_runs: 0,
            radii: Vec::new(),
            flags_seen: RefCell::new(Vec::new()),
        }
    }
}

impl World {
    pub fn add(&mut self, entity: GridEntity, config: Option<TargetingConfig>) -> EntityRef {
        let handle = self.arena.push(entity);
        self.views.push(TargetView::new(handle, config));
        handle
    }

    pub fn entity(name: &str, id: i32, side: i32, x: i32, y: i32, radius: i32) -> GridEntity {
        GridEntity {
            name: name.to_string(),
            id,
            side,
            x,
            y,
            collision_radius: radius,
            ..GridEntity::default()
        }
    }
}

impl GridEntities for World {
    fn grid(&self, entity: EntityRef) -> &GridEntity {
        self.arena.grid(entity)
    }

    fn grid_mut(&mut self, entity: EntityRef) -> &mut GridEntity {
        self.arena.grid_mut(entity)
    }
}

impl TargetViews for World {
    fn view(&self, entity: EntityRef) -> &TargetView {
        &self.views[entity.index()]
    }

    fn view_mut(&mut self, entity: EntityRef) -> &mut TargetView {
        &mut self.views[entity.index()]
    }

    fn accepts_host(
        &self,
        _entity: EntityRef,
        _asker: Option<EntityRef>,
        area_query: bool,
    ) -> bool {
        self.flags_seen.borrow_mut().push(area_query);
        true
    }
}

impl SelectionQueries for World {
    fn candidates(&mut self, _x: i32, _y: i32, radius: i32) -> Vec<EntityRef> {
        self.radii.push(radius);
        self.around.clone()
    }

    fn all_candidates(&mut self) -> Vec<EntityRef> {
        self.around.clone()
    }

    fn release_candidates(&mut self, _candidates: Vec<EntityRef>) {
        self.released += 1;
    }

    fn validate(&self, t: &TargetingState, candidate: Option<EntityRef>, mode: i32) -> bool {
        match self.validate {
            Validate::Standard => {
                reference_validator::validate(t, candidate, mode, self, &StandardValidatorQueries)
            }
            Validate::Always(answer) => answer,
        }
    }

    fn default_target(&self, _t: &TargetingState) -> Option<EntityRef> {
        self.default_target
    }

    fn on_starting_attack(&mut self, _t: &mut TargetingState) {
        self.action_runs += 1;
    }
}

impl multi_target_lookup::Queries for World {
    fn lookup_candidates(&mut self, _x: i32, _y: i32, _radius: i32) -> Vec<EntityRef> {
        self.around.clone()
    }
}

/// A chain owner that installs nothing: every default.
impl crsim_core::pathfinding::target::selection_chain::SelectionChainHost for World {}
