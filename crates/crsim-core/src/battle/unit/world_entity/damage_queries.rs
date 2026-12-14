//! The damage queries, decay, the combat gate, hiding and the untouchable tests, pending damage
//! and damage over time. Split: hiding.rs holds the hiding hooks, gate_host.rs the combat gate.

#[path = "gate_host.rs"]
mod gate_host;
#[path = "hiding.rs"]
mod hiding;

pub use gate_host::*;
pub use hiding::*;

use crate::battle::action::action_holder;
use crate::battle::action::damage_heard::DamageHeard;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::buff_component;
use crate::battle::unit::combat_gate;
use crate::pathfinding::combat::damage_application;
use crate::pathfinding::combat::damage_queries::DamageQueries;
use crate::pathfinding::combat::damage_result::DamageResult;
use crate::pathfinding::combat::hit_points::HitPoints;
use crate::pathfinding::grid_entities::EntityRef;

use super::{count_hit, schedule_damage_taken, shield_hit, with_hit_points};
use super::{WorldEntity, GATED_SLOT, MAX_PENDING_DURATION_MS};

/// The anonymous DamageQueries of `damageQueries(..)` (:1209), with the overloads' captures.
pub struct DamageHost<'a> {
    pub w: &'a mut BattleWorld,
    pub me: EntityRef,
    pub passes_hidden: bool,
    pub dealer: Option<EntityRef>,
    pub buff_after_hits_held: bool,
    pub heard: Option<&'a mut dyn FnMut(&mut BattleWorld)>,
    pub cause: Option<EntityRef>,
    pub reflected: bool,
    pub no_counter: bool,
    /// A 17.456 DamagesHidden buff tick (`HitQueue::hidden_buff_reaches_tunnelling`).
    pub tunnelling_reached: bool,
    /// Native-derived: libg's hit source (+0x18) where it is not `cause`: a buff tick's source, a kill's killer.
    pub taken_source: Option<Option<EntityRef>>,
}

impl DamageQueries for DamageHost<'_> {
    fn heard(&mut self, amount: i32) -> i32 {
        if self.w.we(self.me).action_holder.is_none() {
            return amount;
        }
        let mut hit = DamageHeard::with_counter(amount, self.reflected, self.no_counter, self.cause);
        action_holder::damage_heard(self.w, self.me, &mut hit);
        hit.amount
    }

    fn before_subtraction(&mut self) {
        if let Some(heard) = &mut self.heard {
            heard(self.w);
        }
    }

    fn hit_points_taken(&mut self, _amount: i32) {
        match self.taken_source {
            Some(source) => schedule_damage_taken(self.w, self.me, source, true),
            None => schedule_damage_taken(self.w, self.me, self.cause, false),
        }
    }

    fn hit_counted(&mut self) {
        if let Some(dealer) = self.dealer {
            count_hit(self.w, dealer, self.me, self.buff_after_hits_held);
        }
    }

    fn hit_applied(&mut self) {
        self.w.hits.doom_zeroed(self.me);
    }

    fn crown_tower_target(&self) -> bool {
        self.w.we(self.me).target_view.crown_tower_target
    }

    fn damage_held(&self) -> bool {
        self.w.hits_held
    }

    fn damage_forbidden(&self) -> bool {
        damage_forbidden(self.w, self.me)
    }

    fn hidden(&self) -> bool {
        !self.passes_hidden && hidden(self.w, self.me)
    }

    fn untouchable(&self) -> bool {
        if self.tunnelling_reached && tunnelling(self.w, self.me) {
            return self.w.as_ch(self.me).is_some_and(|c| c.parent.is_some() || c.dodging_damage());
        }
        tunnelling(self.w, self.me) || untouchable_dash(self.w, self.me, true)
    }

    fn battle_ended(&self) -> bool {
        self.w.match_ended
    }

    fn modify_damage(&mut self, damage: i32) -> i32 {
        if let Some((target, percent)) = self.w.hits.entry_reduction_fixed
            && target == self.me
        {
            return buff_component::reduce_by(damage, percent);
        }
        buff_component::damage_reduction(self.w, self.me, damage)
    }

    fn attacker_damage_percent(&self) -> i32 {
        self.cause.and_then(|c| self.w.as_we(c)).map_or(100, |s| s.buffs.damage_percent())
    }

    fn attacker_crown_tower_percent(&self) -> i32 {
        self.cause
            .and_then(|c| self.w.as_we(c))
            .map_or(100, |s| s.buffs.crown_tower_damage_percent())
    }

    fn unkillable(&self) -> bool {
        unkillable(self.w, self.me)
    }
}

/// The NO_DAMAGE test both damage queries share: the entity's tag word holds it.
pub(super) fn damage_forbidden(w: &BattleWorld, me: EntityRef) -> bool {
    let view = &w.we(me).view;
    (view.flags & view.flag_bits.no_damage()) != 0
}

pub fn damage_queries(w: &mut BattleWorld, me: EntityRef) -> DamageHost<'_> {
    damage_queries_hidden(w, me, false)
}

pub fn damage_queries_hidden(w: &mut BattleWorld, me: EntityRef, passes_hidden: bool) -> DamageHost<'_> {
    damage_queries_dealer(w, me, passes_hidden, None, true)
}

fn damage_queries_dealer(
    w: &mut BattleWorld,
    me: EntityRef,
    passes_hidden: bool,
    dealer: Option<EntityRef>,
    buff_after_hits_held: bool,
) -> DamageHost<'_> {
    damage_queries_heard(w, me, passes_hidden, dealer, buff_after_hits_held, None)
}

fn damage_queries_heard<'a>(
    w: &'a mut BattleWorld,
    me: EntityRef,
    passes_hidden: bool,
    dealer: Option<EntityRef>,
    buff_after_hits_held: bool,
    heard: Option<&'a mut dyn FnMut(&mut BattleWorld)>,
) -> DamageHost<'a> {
    damage_queries_cause(w, me, passes_hidden, dealer, buff_after_hits_held, heard, None, false)
}

#[allow(clippy::too_many_arguments)]
fn damage_queries_cause<'a>(
    w: &'a mut BattleWorld,
    me: EntityRef,
    passes_hidden: bool,
    dealer: Option<EntityRef>,
    buff_after_hits_held: bool,
    heard: Option<&'a mut dyn FnMut(&mut BattleWorld)>,
    cause: Option<EntityRef>,
    reflected: bool,
) -> DamageHost<'a> {
    damage_queries_full(w, me, passes_hidden, dealer, buff_after_hits_held, heard, cause, reflected, false)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn damage_queries_full<'a>(
    w: &'a mut BattleWorld,
    me: EntityRef,
    passes_hidden: bool,
    dealer: Option<EntityRef>,
    buff_after_hits_held: bool,
    heard: Option<&'a mut dyn FnMut(&mut BattleWorld)>,
    cause: Option<EntityRef>,
    reflected: bool,
    no_counter: bool,
) -> DamageHost<'a> {
    DamageHost {
        w, me, passes_hidden, dealer, buff_after_hits_held, heard, cause, reflected, no_counter,
        tunnelling_reached: false,
        taken_source: None,
    }
}

impl WorldEntity {
    pub fn decay(&mut self) -> bool {
        let last = self.hit_points.as_mut().expect("decay on an entity with hit points").decay();
        self.refresh_hit_points();
        last
    }

    pub fn add_pending_damage(&mut self, amount: i32, flight_ms: i32) {
        self.view.pending_damage_amount += amount;
        if flight_ms < 0 {
            return;
        }
        let rounded = (flight_ms + 49) / 50 * 50;
        self.view.pending_damage_duration_ms =
            self.view.pending_damage_duration_ms.max(rounded).min(MAX_PENDING_DURATION_MS);
    }
}

/// `passes_hidden` for a 17.456 buff with DamagesHidden (false for a 16.635 row).
pub fn take_damage_over_time(
    w: &mut BattleWorld,
    me: EntityRef,
    damage: i32,
    source: Option<EntityRef>,
    passes_hidden: bool,
) -> DamageResult {
    if let Some(primary) = w.pool_king(me) {
        return take_damage_over_time(w, primary, damage, source, passes_hidden);
    }
    let Some(shield_before) = w.we(me).hit_points.as_ref().map(|hp| hp.shield) else {
        return DamageResult::NOTHING;
    };
    let dealer = source.filter(|&s| w.as_we(s).is_some());
    let tunnelling_reached = passes_hidden && w.hits.hidden_buff_reaches_tunnelling;
    let result = with_hit_points(w, me, |w, hp| {
        let mut queries = damage_queries_dealer(w, me, passes_hidden, dealer, false);
        queries.tunnelling_reached = tunnelling_reached;
        // libg 0x13031ec: a buff tick's hit comes from the buff's source (+0x38).
        queries.taken_source = Some(source);
        damage_application::over_time(hp, damage, &mut queries)
    })
    .expect("hit points checked above");
    shield_hit(w, me, damage, shield_before, source);
    w.we_mut(me).refresh_hit_points();
    result
}
