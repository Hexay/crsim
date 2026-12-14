//! One entity as the selector, validator and range test see it. Arena model: a target view is
//! named by the entity's `EntityRef`; the view's own data lives in the host's slot, reached by
//! `TargetViews::view`, and its geometric getters read the `GridEntity` live through the arena.
//! The hooks the battle installs (acceptance, reference listener, route preparer) are
//! `TargetViews` methods: a wrapper implementing `TargetViews` must forward every one of them.

use super::targeting_config::TargetingConfig;
use super::targeting_state::TargetingState;
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};

/// Who accepts an attacker: the check pathfinding sets, or the host's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Acceptance {
    Always(bool),
    /// `TargetViews::accepts_host` answers (CharacterEntity::accepts).
    Host,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TargetView {
    pub entity: EntityRef,
    pub config: Option<TargetingConfig>,
    pub hit_points: i32,
    pub hit_points_present: bool,
    pub acceptance: Acceptance,
    pub buff_component_present: bool,
    pub pending_damage_key: i32,
    pub hidden_countdown_ms: i32,
    pub crown_tower_target: bool,
    pub summoner_tower_entity: bool,
}

/// The host of the views: the battle world or a fixture.
pub trait TargetViews: GridEntities {
    fn view(&self, entity: EntityRef) -> &TargetView;

    fn view_mut(&mut self, entity: EntityRef) -> &mut TargetView;

    /// The answer of `Acceptance::Host` for `entity`.
    fn accepts_host(
        &self,
        _entity: EntityRef,
        _asker: Option<EntityRef>,
        _area_query: bool,
    ) -> bool {
        true
    }

    /// `TargetingState.referenceListener`, called only when `t.has_reference_listener`.
    fn reference_stored(&mut self, _t: &mut TargetingState, _reference: Option<EntityRef>) {}

    /// `TargetingOutcome.routePreparer`, called only when the outcome's `route_preparer` is set.
    fn prepare_route(&mut self, _t: &TargetingState) {}
}

impl TargetView {
    pub fn new(entity: EntityRef, config: Option<TargetingConfig>) -> Self {
        let summoner_tower_entity = config.as_ref().is_some_and(|c| c.is_summoner_tower);
        TargetView {
            entity,
            config,
            hit_points: 0,
            hit_points_present: true,
            acceptance: Acceptance::Always(true),
            buff_component_present: false,
            pending_damage_key: 0,
            hidden_countdown_ms: 0,
            crown_tower_target: false,
            summoner_tower_entity,
        }
    }

    pub fn accepts_attacker(
        &self,
        w: &impl TargetViews,
        asker: Option<EntityRef>,
        acceptance_flag: bool,
    ) -> bool {
        match self.acceptance {
            Acceptance::Always(accepts) => accepts,
            Acceptance::Host => w.accepts_host(self.entity, asker, acceptance_flag),
        }
    }

    pub fn set_accepts_attacker(&mut self, accepts: bool) {
        self.acceptance = Acceptance::Always(accepts);
    }

    pub fn pending_damage_amount(&self, w: &impl GridEntities) -> i32 {
        w.grid(self.entity).pending_damage_amount
    }

    pub fn pending_damage_duration(&self, w: &impl GridEntities) -> i32 {
        w.grid(self.entity).pending_damage_duration_ms
    }

    pub fn x(&self, w: &impl GridEntities) -> i32 {
        w.grid(self.entity).x
    }

    pub fn y(&self, w: &impl GridEntities) -> i32 {
        w.grid(self.entity).y
    }

    pub fn z(&self, w: &impl GridEntities) -> i32 {
        w.grid(self.entity).z_total()
    }

    pub fn radius(&self, w: &impl GridEntities) -> i32 {
        w.grid(self.entity).collision_radius
    }

    pub fn id(&self, w: &impl GridEntities) -> i32 {
        w.grid(self.entity).id
    }

    pub fn name<'a>(&self, w: &'a (impl GridEntities + ?Sized)) -> &'a str {
        &w.grid(self.entity).name
    }

    pub fn alive(&self, w: &impl GridEntities) -> bool {
        w.grid(self.entity).alive
    }

    pub fn building(&self, w: &impl GridEntities) -> bool {
        w.grid(self.entity).building
    }

    pub fn crown_tower(&self, w: &impl GridEntities) -> bool {
        w.grid(self.entity).crown_tower
    }

    pub fn air(&self, w: &impl GridEntities) -> bool {
        w.grid(self.entity).air
    }

    pub fn ground(&self, w: &impl GridEntities) -> bool {
        !w.grid(self.entity).air
    }

    pub fn tower_flag(&self, w: &impl GridEntities) -> bool {
        (w.grid(self.entity).king_candidate & 1) != 0
    }

    pub fn presence_flag(&self, w: &impl GridEntities) -> bool {
        (w.grid(self.entity).targetable & 1) != 0
    }

    pub fn squared_distance_reduction(&self, w: &impl GridEntities) -> i32 {
        w.grid(self.entity).squared_distance_reduction
    }

    pub fn summoner_tower_column(&self) -> bool {
        self.config.as_ref().is_some_and(|c| c.is_summoner_tower)
    }
}
