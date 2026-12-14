//! What the candidate selector needs from outside the targeting pass: candidates, the validator's
//! answers and the default target. The implementor is also the arena (`TargetViews`); the
//! attacker's `TargetingState` arrives as `t`, since the caller holds it `&mut` meanwhile.

use super::target_view::{TargetView, TargetViews};
use super::targeting_state::TargetingState;
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::grid_entity::GridEntity;

pub trait SelectionQueries: TargetViews {
    fn candidates(&mut self, x: i32, y: i32, radius: i32) -> Vec<EntityRef>;

    fn all_candidates(&mut self) -> Vec<EntityRef>;

    fn release_candidates(&mut self, _candidates: Vec<EntityRef>) {}

    fn validate(&self, t: &TargetingState, candidate: Option<EntityRef>, mode: i32) -> bool;

    fn carries_deprioritizing_buff(&self, _candidate: EntityRef) -> bool {
        false
    }

    fn default_target(&self, t: &TargetingState) -> Option<EntityRef>;

    fn touchdown_mode(&self) -> bool {
        false
    }

    fn on_starting_attack(&mut self, _t: &mut TargetingState) {}
}

/// No selection queries (e.g. TargetingVisit's drop): the host alone. `on_starting_attack` keeps
/// the no-op default; every other query is a caller bug and panics.
pub struct NoSelectionQueries<'a, H: TargetViews + ?Sized>(pub &'a mut H);

impl<H: TargetViews + ?Sized> GridEntities for NoSelectionQueries<'_, H> {
    fn grid(&self, entity: EntityRef) -> &GridEntity {
        self.0.grid(entity)
    }

    fn grid_mut(&mut self, entity: EntityRef) -> &mut GridEntity {
        self.0.grid_mut(entity)
    }

    fn beside_building_answer(&self, entity: EntityRef) -> bool {
        self.0.beside_building_answer(entity)
    }
}

impl<H: TargetViews + ?Sized> TargetViews for NoSelectionQueries<'_, H> {
    fn view(&self, entity: EntityRef) -> &TargetView {
        self.0.view(entity)
    }

    fn view_mut(&mut self, entity: EntityRef) -> &mut TargetView {
        self.0.view_mut(entity)
    }

    fn accepts_host(&self, entity: EntityRef, asker: Option<EntityRef>, area_query: bool) -> bool {
        self.0.accepts_host(entity, asker, area_query)
    }

    fn reference_stored(&mut self, t: &mut TargetingState, reference: Option<EntityRef>) {
        self.0.reference_stored(t, reference);
    }

    fn prepare_route(&mut self, t: &TargetingState) {
        self.0.prepare_route(t);
    }
}

impl<H: TargetViews + ?Sized> SelectionQueries for NoSelectionQueries<'_, H> {
    fn candidates(&mut self, _x: i32, _y: i32, _radius: i32) -> Vec<EntityRef> {
        panic!("queries is null")
    }

    fn all_candidates(&mut self) -> Vec<EntityRef> {
        panic!("queries is null")
    }

    fn release_candidates(&mut self, _candidates: Vec<EntityRef>) {
        panic!("queries is null")
    }

    fn validate(&self, _t: &TargetingState, _candidate: Option<EntityRef>, _mode: i32) -> bool {
        panic!("queries is null")
    }

    fn carries_deprioritizing_buff(&self, _candidate: EntityRef) -> bool {
        panic!("queries is null")
    }

    fn default_target(&self, _t: &TargetingState) -> Option<EntityRef> {
        panic!("queries is null")
    }

    fn touchdown_mode(&self) -> bool {
        panic!("queries is null")
    }
}
