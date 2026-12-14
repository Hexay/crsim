//! The post-hook (the king's visit, the state visit and
//! the combat gate) and the hit-points and targeting components' visits, with the hosts they
//! build: the tower's setter host and the selection chain's host.

use std::mem;

use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::combat_gate::WorldViews;
use crate::battle::unit::world_entity;
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::grid_entity::GridEntity;
use crate::pathfinding::grid_state_setter::{GridStateSetter, GridStateSetterHost};
use crate::pathfinding::r#move::movement_state::MovementState;
use crate::pathfinding::state::entity_state_visit;
use crate::pathfinding::state::resume_helper;
use crate::pathfinding::state::state_queries::NoHooks;
use crate::pathfinding::state::state_timers::StateTimers;
use crate::pathfinding::state::state_visit_globals::StateVisitGlobals;
use crate::pathfinding::target::selection_chain::{SelectionChain, SelectionChainHost};
use crate::pathfinding::target::target_view::{TargetView, TargetViews};
use crate::pathfinding::target::targeting_config::TargetingConfig;
use crate::pathfinding::target::targeting_state::TargetingState;
use crate::pathfinding::target::targeting_visit;
use crate::pathfinding::target::validator_queries::ValidatorQueries;

use super::TARGETING_SLOT;

pub fn post_hook(w: &mut BattleWorld, me: EntityRef) {
    if w.tower(me).data().king {
        w.king_visit(me);
    }
    let tower = w.tower_mut(me);
    tower.state_calls.clear();
    let mut calls = mem::take(&mut tower.state_calls);
    let mut timers = mem::take(&mut tower.timers);
    let config = tower.state_config.clone();
    let queries = tower.state_queries();
    let setter = tower.setter.clone();
    let mut targeting = take_targeting(w, me);
    let mut host = TowerSetterHost { targeting: Some(&mut targeting) };
    entity_state_visit::state_visit(
        &mut WorldViews::new(w),
        me,
        &mut timers,
        None,
        &config,
        &StateVisitGlobals::standard(),
        &queries,
        &mut NoHooks,
        &mut calls,
        &mut setter.with_host(&mut host),
    );
    w.we_mut(me).targeting = targeting;
    let tower = w.tower_mut(me);
    tower.timers = timers;
    tower.state_calls = calls;
    let on = w.we(me).base.is_active(TARGETING_SLOT);
    // setter::prepareRoute: a tower has no movement component, so it returns at once.
    world_entity::combat_gate(w, me, on, |_| {});
    let tower = w.tower_mut(me);
    if tower.holding_fire {
        tower.entity.base.set_active(TARGETING_SLOT, false);
    }
}

pub fn visit_hit_points(w: &mut BattleWorld, me: EntityRef) {
    w.hits.empty_queued_total(me);
}

/// Gotcha: the selection and the targeting are out of the world while the visit runs, so a hook
/// that reaches them through `w` sees placeholders; the index is shared.
pub fn visit_targeting(w: &mut BattleWorld, me: EntityRef) {
    let config = w.tower(me).state_config.clone();
    let queries = w.tower_mut(me).state_queries();
    let setter = w.tower(me).setter.clone();
    let mut selection = mem::replace(&mut w.we_mut(me).selection, SelectionChain::new(0));
    let mut targeting = take_targeting(w, me);
    let index = w.index.share();
    selection.begin_tick();
    let mut outcome = mem::take(&mut selection.outcome);
    {
        let mut host = TowerSelectionHost { views: WorldViews::new(w), me, setter: &setter };
        let mut chain = selection.queries(&index, &mut host);
        targeting_visit::targeting_visit(&mut targeting, me, None, &mut chain, &mut outcome);
    }
    if outcome.resume_requested {
        let mut host = TowerSetterHost { targeting: Some(&mut targeting) };
        let mut calls = Vec::new();
        resume_helper::resume(
            &mut WorldViews::new(w),
            me,
            &config,
            &queries,
            &mut calls,
            &mut setter.with_host(&mut host),
        );
    }
    selection.outcome = outcome;
    let entity = w.we_mut(me);
    entity.selection = selection;
    entity.targeting = targeting;
}

fn take_targeting(w: &mut BattleWorld, me: EntityRef) -> TargetingState {
    let placeholder = TargetingState::new(me, TargetingConfig::default());
    mem::replace(&mut w.we_mut(me).targeting, placeholder)
}

/// A grid state setter over the tower's view and targeting: no movement, no chain.
pub struct TowerSetterHost<'t> {
    pub targeting: Option<&'t mut TargetingState>,
}

impl<W: GridEntities + ?Sized> GridStateSetterHost<W> for TowerSetterHost<'_> {
    fn movement(&mut self) -> Option<&mut MovementState> {
        None
    }

    fn targeting(&mut self) -> Option<&mut TargetingState> {
        self.targeting.as_deref_mut()
    }

    fn casting_timers(&mut self) -> &mut StateTimers {
        unreachable!("a tower's setter has no casting state")
    }

    fn prepare_route(&mut self, _w: &mut W) {}
}

/// The selection chain's host for a tower: the callbacks `world_entity::construct` installs, and
/// the tower's setter as the chain's state setter.
pub struct TowerSelectionHost<'a, 'p, 's> {
    pub views: WorldViews<'a, 'p>,
    pub me: EntityRef,
    pub setter: &'s GridStateSetter,
}

impl GridEntities for TowerSelectionHost<'_, '_, '_> {
    fn grid(&self, entity: EntityRef) -> &GridEntity {
        self.views.grid(entity)
    }

    fn grid_mut(&mut self, entity: EntityRef) -> &mut GridEntity {
        self.views.grid_mut(entity)
    }

    fn beside_building_answer(&self, entity: EntityRef) -> bool {
        self.views.beside_building_answer(entity)
    }
}

impl TargetViews for TowerSelectionHost<'_, '_, '_> {
    fn view(&self, entity: EntityRef) -> &TargetView {
        self.views.view(entity)
    }

    fn view_mut(&mut self, entity: EntityRef) -> &mut TargetView {
        self.views.view_mut(entity)
    }

    fn accepts_host(&self, entity: EntityRef, asker: Option<EntityRef>, area_query: bool) -> bool {
        self.views.accepts_host(entity, asker, area_query)
    }

    fn reference_stored(&mut self, t: &mut TargetingState, reference: Option<EntityRef>) {
        self.views.reference_stored(t, reference);
    }

    fn prepare_route(&mut self, t: &TargetingState) {
        self.views.prepare_route(t);
    }
}

impl SelectionChainHost for TowerSelectionHost<'_, '_, '_> {
    fn validator_queries(&self) -> &impl ValidatorQueries {
        &self.views
    }

    fn hit_sink(
        &mut self,
        t: &mut TargetingState,
        target: Option<EntityRef>,
        sequence_index: i32,
        _extra_targets: i32,
        last: bool,
    ) -> bool {
        world_entity::hit_sink(self.views.w, self.me, t, target, sequence_index, last)
    }

    fn attack_timers_held(&self) -> bool {
        self.views.w.match_ended
    }

    fn time_scaler(&self, base_ms: i32) -> i32 {
        self.views.w.we(self.me).buffs.hit_speed(base_ms)
    }

    fn window_walk(&self, attack_timer_ms: i32) -> i32 {
        self.views.w.we(self.me).data.attack_sequence.window_at(attack_timer_ms)
    }

    fn deprioritizing_buff_carrier(&self, candidate: EntityRef) -> bool {
        match &self.views.w.we(self.me).data.ignore_targets_with_buff {
            Some(ranked) => self.views.w.we(candidate).buffs.carries(ranked),
            None => false,
        }
    }

    fn state_setter(
        &mut self,
        t: &mut TargetingState,
        _movement: Option<&mut MovementState>,
        entity: EntityRef,
        new_state: i32,
    ) {
        let mut host = TowerSetterHost { targeting: Some(t) };
        self.setter.set_state(&mut self.views, &mut host, entity, new_state);
    }

    fn stops_without_target(&self, t: &TargetingState) -> bool {
        let w = &*self.views.w;
        let aoe_without_target = world_entity::aoe_attacks_without_target(w);
        world_entity::stops_without_target(&w.we(self.me).data, t.burst_progress_ms, aoe_without_target)
    }
}
