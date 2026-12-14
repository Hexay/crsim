//! The drain's action and typed hits, kills and drains, and `die` and `side_of` (split from
//! damage.rs). The bare `take_drain` (world_entity.rs) stays for the ladder; `take_drain_in` is the
//! full one with the shield's notice.

use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::battle::unit::entity_deaths;
use crate::pathfinding::combat::damage_application;
use crate::pathfinding::combat::damage_result::DamageResult;
use crate::pathfinding::grid_entities::EntityRef;

use super::{
    damage_queries, damage_queries_full, hidden, reachable_while_hidden, refuse_reflect, shield_hit,
    with_hit_points,
};

#[allow(clippy::too_many_arguments)]
pub fn take_action_damage(
    w: &mut BattleWorld,
    me: EntityRef,
    dealer: Option<EntityRef>,
    cause: Option<EntityRef>,
    amount: i32,
    reflected: bool,
    passes_hidden: bool,
    direction_x: i32,
    direction_y: i32,
) -> DamageResult {
    if let Some(primary) = w.pool_king(me) {
        return take_action_damage(
            w, primary, dealer, cause, amount, reflected, passes_hidden, direction_x, direction_y,
        );
    }
    let Some(shield_before) = w.we(me).hit_points.as_ref().map(|hp| hp.shield) else {
        return DamageResult::NOTHING;
    };
    if reflected {
        refuse_reflect(w, me, "a damage-taking action's Reflected hit");
    }
    if passes_hidden && hidden(w, me) && !reachable_while_hidden(w, me) {
        crate::refuse!(
            "a damage that reaches hidden units reaches {}, which is not modelled",
            w.we(me).name()
        );
    }
    if w.holder.action_damage_reads_visit_dash && w.as_ch(me).is_some_and(|c| c.dodged_at_visit()) {
        return DamageResult::NOTHING;
    }
    let result = with_hit_points(w, me, |w, hp| {
        let mut queries = damage_queries_full(w, me, passes_hidden, dealer, true, None, cause, reflected, false);
        damage_application::damage(hp, amount, 0, direction_x, direction_y, &mut queries)
    })
    .expect("hit points");
    shield_hit(w, me, amount, shield_before, cause);
    w.we_mut(me).refresh_hit_points();
    crate::trace!(w, "HitpointComp_takeHit", w.base_id(me), amount, result.applied, dealer.map(|d| w.base_id(d)), result.died);
    result
}

#[allow(clippy::too_many_arguments)]
pub fn take_typed_hit(
    w: &mut BattleWorld,
    me: EntityRef,
    source: Option<EntityRef>,
    amount: i32,
    damage_id: i32,
    direction_x: i32,
    direction_y: i32,
) -> DamageResult {
    take_typed_hit_caused(w, me, source, source, amount, damage_id, direction_x, direction_y)
}

#[allow(clippy::too_many_arguments)]
pub fn take_typed_hit_caused(
    w: &mut BattleWorld,
    me: EntityRef,
    dealer: Option<EntityRef>,
    cause: Option<EntityRef>,
    amount: i32,
    damage_id: i32,
    direction_x: i32,
    direction_y: i32,
) -> DamageResult {
    if let Some(primary) = w.pool_king(me) {
        return w.with_struck_dedupe(me, primary, |w| {
            take_typed_hit_caused(w, primary, dealer, cause, amount, damage_id, direction_x, direction_y)
        });
    }
    let source = dealer;
    if dealer.is_some() {
        refuse_reflect(w, me, "a typed hit");
    }
    let shield_before = w.we(me).hit_points.as_ref().expect("an entity with hit points").shield;
    let result = with_hit_points(w, me, |w, hp| {
        let mut queries = damage_queries_full(w, me, false, source, false, None, cause, false, false);
        damage_application::typed_hit(hp, amount, damage_id, direction_x, direction_y, &mut queries)
    })
    .expect("hit points");
    shield_hit(w, me, amount, shield_before, cause);
    w.we_mut(me).refresh_hit_points();
    crate::trace!(w, "HitpointComp_takeHit", w.base_id(me), amount, result.applied, dealer.map(|d| w.base_id(d)), result.died);
    result
}

pub fn take_kill(w: &mut BattleWorld, me: EntityRef) -> DamageResult {
    let amount = w.we(me).kill_amount();
    take_kill_by(w, me, amount, None, None)
}

pub fn take_kill_by(
    w: &mut BattleWorld,
    me: EntityRef,
    amount: i32,
    dealer: Option<EntityRef>,
    cause: Option<EntityRef>,
) -> DamageResult {
    if let Some(primary) = w.pool_king(me) {
        return take_kill_by(w, primary, amount, dealer, cause);
    }
    let Some(shield_before) = w.we(me).hit_points.as_ref().map(|hp| hp.shield) else {
        return DamageResult::NOTHING;
    };
    if dealer.is_some() || cause.is_some() {
        refuse_reflect(w, me, "a kill");
    }
    let result = with_hit_points(w, me, |w, hp| {
        let mut queries = damage_queries_full(w, me, false, dealer, true, None, None, false, false);
        // libg HitpointComp_kill (0x12fc4d4) queues the kill from its killer, null for a clearing or circle kill.
        queries.taken_source = Some(cause);
        damage_application::kill_queued(hp, amount, &mut queries)
    })
    .expect("hit points");
    shield_hit(w, me, amount, shield_before, cause);
    w.we_mut(me).refresh_hit_points();
    crate::trace!(w, "HitpointComp_takeHit", w.base_id(me), amount, result.applied, dealer.map(|d| w.base_id(d)), result.died);
    result
}

pub fn die(w: &mut BattleWorld, me: EntityRef, attacker: Option<EntityRef>) {
    let side = side_of(w, attacker);
    die_by_side(w, me, attacker, side);
}

/// In 2v2 a partner king's
/// death is its pool's: the primary dies and the partner is emptied (`BattleWorld::pool_king`).
pub fn die_by_side(w: &mut BattleWorld, me: EntityRef, attacker: Option<EntityRef>, killing_side: i32) {
    if let Some(primary) = w.pool_king(me) {
        return die_by_side(w, primary, attacker, killing_side);
    }
    crate::trace!(w, "LogicCharacter_onDeath", w.base_id(me), attacker.map(|a| w.base_id(a)), killing_side);
    entity_deaths::entity_died(w, me, attacker, killing_side);
    w.empty_pool_partner(me);
}

pub fn side_of(w: &BattleWorld, attacker: Option<EntityRef>) -> i32 {
    let Some(attacker) = attacker else {
        return -1;
    };
    match w.slot(attacker) {
        Slot::Tower(t) => t.entity.side(),
        Slot::Character(c) => c.entity.side(),
        Slot::Projectile(p) => p.side,
        Slot::AreaEffect(a) => a.side,
        Slot::ActionOwner(_) => -1,
    }
}

pub fn take_kamikaze_drain(w: &mut BattleWorld, me: EntityRef, damage: i32) -> DamageResult {
    if let Some(primary) = w.pool_king(me) {
        return take_kamikaze_drain(w, primary, damage);
    }
    let Some(shield_before) = w.we(me).hit_points.as_ref().map(|hp| hp.shield) else {
        return DamageResult::NOTHING;
    };
    refuse_reflect(w, me, "a Kamikaze drain");
    let result = with_hit_points(w, me, |w, hp| {
        let mut queries = damage_queries_full(w, me, false, Some(me), true, None, None, false, false);
        damage_application::kamikaze_drain(hp, damage, &mut queries)
    })
    .expect("hit points");
    shield_hit(w, me, damage, shield_before, Some(me));
    w.we_mut(me).refresh_hit_points();
    result
}

/// With `w`: the queries and the shield's notice.
pub fn take_drain_in(w: &mut BattleWorld, me: EntityRef, damage: i32) -> DamageResult {
    if let Some(primary) = w.pool_king(me) {
        return take_drain_in(w, primary, damage);
    }
    let Some(shield_before) = w.we(me).hit_points.as_ref().map(|hp| hp.shield) else {
        return DamageResult::NOTHING;
    };
    let result = with_hit_points(w, me, |w, hp| {
        let mut queries = damage_queries(w, me);
        damage_application::drain(hp, damage, &mut queries)
    })
    .expect("hit points");
    shield_hit(w, me, damage, shield_before, None);
    w.we_mut(me).refresh_hit_points();
    result
}
