//! The selection chain's host for a character's targeting visit: what WorldEntity's constructor
//! and CharacterEntity's install on the chain, answered by
//! delegating to the world and the unit.
//!
//! Gotcha: the visit holds the targeting state, the chain and a copy of the movement out of the
//! slot. Calls that reach battle code put the targeting back for their span (a `&TargetingState`
//! goes back as a copy whose writes are dropped) and keep the slot's movement canonical: the copy
//! is refreshed from it before each state change and written back after.

use crate::battle::data::client_17_456;
use crate::battle::unit::battle_validator_queries::BattleValidatorQueries;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::world_entity;
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::grid_entity::GridEntity;
use crate::pathfinding::r#move::movement_state::MovementState;
use crate::pathfinding::target::selection_chain::{SelectionChain, SelectionChainHost, SelectionChainQueries};
use crate::pathfinding::target::targeting_config::TargetingConfig;
use crate::pathfinding::target::target_view::{TargetView, TargetViews};
use crate::pathfinding::target::targeting_state::TargetingState;
use crate::pathfinding::target::validator_queries::ValidatorQueries;

use super::{swap_with_slot, unit_mut, unit_ref};

const ALLOW_AOE_ATTACKS_WITHOUT_TARGET: &str = "ALLOW_AOE_ATTACKS_WITHOUT_TARGET";

pub struct TargetingHost<'a> {
    pub w: &'a mut BattleWorld,
    pub me: EntityRef,
    has_movement: bool,
    /// The copy's dash time as last synced, to put the visit's own write back.
    synced_dash_time_ms: Option<i32>,
}

impl<'a> TargetingHost<'a> {
    pub fn new(w: &'a mut BattleWorld, me: EntityRef, has_movement: bool, synced: Option<i32>) -> Self {
        TargetingHost { w, me, has_movement, synced_dash_time_ms: synced }
    }

    /// After the visit: the dash time the visit itself zeroed on its copy.
    pub fn finish(&mut self, movement: Option<&MovementState>) {
        if let (Some(m), Some(seen)) = (movement, self.synced_dash_time_ms)
            && m.dash_time_ms != seen
        {
            unit_mut(self.w, self.me).movement.dash_time_ms = m.dash_time_ms;
        }
    }

    fn sync_in(&mut self, movement: &mut Option<&mut MovementState>) {
        if let Some(m) = movement.as_deref_mut() {
            m.clone_from(&unit_ref(self.w, self.me).movement);
        }
    }

    fn sync_out(&mut self, movement: &Option<&mut MovementState>) {
        if let Some(m) = movement.as_deref() {
            unit_mut(self.w, self.me).movement.clone_from(m);
            self.synced_dash_time_ms = Some(m.dash_time_ms);
        }
    }

    /// Runs `f` with `t` back in the unit's slot.
    fn with_targeting<R>(&mut self, t: &mut TargetingState, f: impl FnOnce(&mut BattleWorld) -> R) -> R {
        swap_with_slot(self.w, self.me, None, Some(t), None);
        let r = f(self.w);
        swap_with_slot(self.w, self.me, None, Some(t), None);
        r
    }

    /// Runs `f` with a copy of `t` in the unit's slot; its writes are dropped.
    fn with_targeting_copy<R>(&mut self, t: &TargetingState, f: impl FnOnce(&mut BattleWorld) -> R) -> R {
        let mut copy = t.clone();
        self.with_targeting(&mut copy, f)
    }
}

/// Runs `f` on the unit's targeting and its selection chain's queries outside a visit
/// (the unit's selection used as the targeting's queries), both taken out of the slot for the span.
pub fn with_selection_queries<R>(
    w: &mut BattleWorld,
    me: EntityRef,
    f: impl FnOnce(&mut TargetingState, &mut SelectionChainQueries<'_, TargetingHost<'_>>) -> R,
) -> R {
    let placeholder = TargetingState::new(EntityRef(u32::MAX), TargetingConfig::default());
    let mut t = std::mem::replace(&mut w.ch_mut(me).entity.targeting, placeholder);
    let mut selection = std::mem::replace(&mut w.ch_mut(me).entity.selection, SelectionChain::new(0));
    let index = w.index.share();
    let r = {
        let mut host = TargetingHost::new(w, me, false, None);
        let mut queries = selection.queries(&index, &mut host);
        f(&mut t, &mut queries)
    };
    let c = w.ch_mut(me);
    c.entity.targeting = t;
    c.entity.selection = selection;
    r
}

impl GridEntities for TargetingHost<'_> {
    fn grid(&self, entity: EntityRef) -> &GridEntity {
        self.w.grid(entity)
    }

    fn grid_mut(&mut self, entity: EntityRef) -> &mut GridEntity {
        self.w.grid_mut(entity)
    }

    fn beside_building_answer(&self, entity: EntityRef) -> bool {
        self.w.beside_building_answer(entity)
    }
}

impl TargetViews for TargetingHost<'_> {
    fn view(&self, entity: EntityRef) -> &TargetView {
        &self.w.we(entity).target_view
    }

    fn view_mut(&mut self, entity: EntityRef) -> &mut TargetView {
        &mut self.w.we_mut(entity).target_view
    }

    /// The target view's acceptance: `character_entity::accepts`.
    fn accepts_host(&self, entity: EntityRef, asker: Option<EntityRef>, area_query: bool) -> bool {
        super::accepts(self.w, entity, asker, area_query)
    }

    /// The targeting's reference listener: `world_entity::reference_stored`.
    /// Gotcha: the live state goes back, not a copy; MusketeerSnipe's notice resets the attack
    /// sequence index.
    fn reference_stored(&mut self, t: &mut TargetingState, reference: Option<EntityRef>) {
        let owner = t.owner;
        self.with_targeting(t, |w| world_entity::reference_stored(w, owner, reference));
    }

    /// The outcome's route preparer: `character_entity::prepare_route`.
    fn prepare_route(&mut self, t: &TargetingState) {
        let me = self.me;
        self.with_targeting_copy(t, |w| super::prepare_route(w, me));
    }
}

impl SelectionChainHost for TargetingHost<'_> {
    /// The world's validator queries.
    fn validator_queries(&self) -> &impl ValidatorQueries {
        &*self.w
    }

    /// `setHitSink` (WorldEntity:318): `refuseHit()` then the hit's application.
    fn hit_sink(
        &mut self,
        t: &mut TargetingState,
        target: Option<EntityRef>,
        sequence_index: i32,
        _extra_targets: i32,
        last: bool,
    ) -> bool {
        world_entity::hit_sink(self.w, self.me, t, target, sequence_index, last)
    }

    /// `setAttackTimersHeld(world::isMatchEnded)` (WorldEntity:309).
    fn attack_timers_held(&self) -> bool {
        self.w.match_ended
    }

    // 17.456 Targeting_visit keeps a frozen dash windup.
    fn has_buff_component(&self) -> bool {
        client_17_456::plays(self.w.records().tables().version())
    }

    fn touchdown_mode(&self) -> bool {
        self.w.touchdown_mode()
    }

    /// `setTimeScaler(buffs::hitSpeed)` (WorldEntity:325).
    fn time_scaler(&self, base_ms: i32) -> i32 {
        self.w.ch(self.me).entity.buffs.hit_speed(base_ms)
    }

    /// `setWindowWalk(..)` (WorldEntity:327).
    fn window_walk(&self, attack_timer_ms: i32) -> i32 {
        self.w.ch(self.me).entity.data.attack_sequence.window_at(attack_timer_ms)
    }

    /// `setDeprioritizingBuffCarrier(..)` (WorldEntity:334), only for a row that ranks one.
    fn deprioritizing_buff_carrier(&self, candidate: EntityRef) -> bool {
        match &self.w.ch(self.me).entity.data.ignore_targets_with_buff {
            Some(ranked) => self.w.we(candidate).buffs.carries(ranked),
            None => false,
        }
    }

    /// `unit.selection().setStateSetter(setter)` (CharacterEntity:780).
    fn state_setter(
        &mut self,
        t: &mut TargetingState,
        mut movement: Option<&mut MovementState>,
        entity: EntityRef,
        new_state: i32,
    ) {
        assert_eq!(entity, self.me, "the unit's setter is asked only about the unit");
        self.sync_in(&mut movement);
        super::set_state_held(self.w, self.me, movement.as_deref_mut(), Some(t), new_state);
        self.sync_out(&movement);
    }

    /// `setStopsWithoutTarget(..)` (WorldEntity:316).
    fn stops_without_target(&self, t: &TargetingState) -> bool {
        let aoe = self
            .w
            .records
            .as_ref()
            .is_some_and(|r| matches!(r.global_boolean(ALLOW_AOE_ATTACKS_WITHOUT_TARGET), Ok(true)));
        let data = &self.w.ch(self.me).entity.data;
        world_entity::stops_without_target(data, t.burst_progress_ms, aoe)
    }

    /// The starting-attack hook, only with the column. Live: a row
    /// scheduled inside an action pass starts at once and writes the targeting.
    fn starting_attack(&mut self, t: &mut TargetingState) {
        if self.w.ch(self.me).entity.data.on_starting_attack_action.is_none() {
            return;
        }
        let me = self.me;
        self.with_targeting(t, |w| super::starting_attack(w, me));
    }

    /// The turn hook: `character_entity::turn_toward`.
    fn turn(&mut self, reference: Option<EntityRef>) {
        super::turn_toward(self.w, self.me, reference);
    }

    /// `setDasher(dasher)` (CharacterEntity:791), only with a dash cooldown.
    fn dasher_in_dash_range(&self, t: &TargetingState, reference: EntityRef) -> bool {
        self.w.ch(self.me).entity.data.dash_cooldown > 0
            && super::dasher_in_dash_range(self.w, self.me, t, reference)
    }

    /// The live state goes to the setter, not a copy.
    fn dasher_start_dash(
        &mut self,
        t: &mut TargetingState,
        mut movement: Option<&mut MovementState>,
        x: i32,
        y: i32,
        radius: i32,
    ) {
        if self.w.ch(self.me).entity.data.dash_cooldown <= 0 {
            return;
        }
        debug_assert_eq!(movement.is_some(), self.has_movement);
        self.sync_in(&mut movement);
        super::dasher_start_dash(self.w, self.me, movement.as_deref_mut(), Some(t), x, y, radius);
        self.sync_out(&movement);
    }
}

/// The world's validator queries: the world answers as its `BattleValidatorQueries`.
impl ValidatorQueries for BattleWorld {
    fn pending_damage_accepted(&self, target: EntityRef, amount: i32) -> bool {
        BattleValidatorQueries { w: self }.pending_damage_accepted(target, amount)
    }

    fn pending_damage_is_recent(&self, target: EntityRef, duration: i32) -> bool {
        BattleValidatorQueries { w: self }.pending_damage_is_recent(target, duration)
    }

    fn attack_sequence_rejects(&self, target: EntityRef) -> bool {
        BattleValidatorQueries { w: self }.attack_sequence_rejects(target)
    }

    fn unkillable(&self, target: EntityRef) -> bool {
        BattleValidatorQueries { w: self }.unkillable(target)
    }

    fn pending_damage_buff_holds(&self, target: EntityRef) -> bool {
        BattleValidatorQueries { w: self }.pending_damage_buff_holds(target)
    }

    fn committed_damage(&self, target: EntityRef, key: i32) -> i32 {
        BattleValidatorQueries { w: self }.committed_damage(target, key)
    }

    // Native-derived.
    /// 2v2 seats four avatars, so the validator drops a held king once it has 0 hit points: an
    /// emptied partner king (`BattleWorld::empty_pool_partner`). Units that revalidate leave it, the
    /// rest keep it: 123411 t2828 (GoblinBrawlers keep), 194856 t1593 and 202219 t617 (Giants leave).
    fn avatar_count(&self) -> i32 {
        if self.team_vs_team() { 4 } else { 2 }
    }

    // Native-derived: a 2v2 king maps to its tower slot.
    fn maps_to_tower_slot(&self, target: EntityRef) -> bool {
        self.team_vs_team() && self.as_tower(target).is_some_and(|t| t.data().king)
    }
}
