//! The damage entries, reflection, death switches and the candidates. Split: takes.rs holds
//! `die` and `sideOf`.

use crate::battle::data::client_17_456;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::battle::unit::buff_component;
use crate::battle::unit::character_entity;
use crate::pathfinding::combat::damage_application;
use crate::pathfinding::combat::damage_queries::DamageQueries;
use crate::pathfinding::combat::damage_result::DamageResult;
use crate::pathfinding::grid_entities::EntityRef;

use super::damage_queries::{damage_forbidden, damage_queries_full};
use super::{count_hit, opposing, schedule_damage_taken, shield_hit, team, unkillable, with_hit_points};

pub fn take_damage(w: &mut BattleWorld, me: EntityRef, damage: i32, dedupe_id: i32, direction_x: i32, direction_y: i32) -> DamageResult {
    take_damage_hidden(w, me, damage, dedupe_id, direction_x, direction_y, false)
}

pub fn take_damage_hidden(
    w: &mut BattleWorld,
    me: EntityRef,
    damage: i32,
    dedupe_id: i32,
    direction_x: i32,
    direction_y: i32,
    passes_hidden: bool,
) -> DamageResult {
    take_damage_from(w, me, damage, dedupe_id, direction_x, direction_y, passes_hidden, None, None)
}

#[allow(clippy::too_many_arguments)]
pub fn take_damage_from(
    w: &mut BattleWorld,
    me: EntityRef,
    damage: i32,
    dedupe_id: i32,
    direction_x: i32,
    direction_y: i32,
    passes_hidden: bool,
    dealer: Option<EntityRef>,
    cause: Option<EntityRef>,
) -> DamageResult {
    take_damage_heard(w, me, damage, dedupe_id, direction_x, direction_y, passes_hidden, dealer, cause, None)
}

#[allow(clippy::too_many_arguments)]
pub fn take_damage_heard(
    w: &mut BattleWorld,
    me: EntityRef,
    damage: i32,
    dedupe_id: i32,
    direction_x: i32,
    direction_y: i32,
    passes_hidden: bool,
    dealer: Option<EntityRef>,
    cause: Option<EntityRef>,
    heard: Option<&mut dyn FnMut(&mut BattleWorld)>,
) -> DamageResult {
    take_damage_full(
        w, me, damage, dedupe_id, direction_x, direction_y, passes_hidden, dealer, cause, heard, false,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn take_damage_full(
    w: &mut BattleWorld,
    me: EntityRef,
    damage: i32,
    dedupe_id: i32,
    direction_x: i32,
    direction_y: i32,
    passes_hidden: bool,
    dealer: Option<EntityRef>,
    cause: Option<EntityRef>,
    heard: Option<&mut dyn FnMut(&mut BattleWorld)>,
    no_counter: bool,
) -> DamageResult {
    if let Some(primary) = w.pool_king(me) {
        return w.with_struck_dedupe(me, primary, |w| {
            take_damage_full(
                w, primary, damage, dedupe_id, direction_x, direction_y, passes_hidden, dealer, cause, heard,
                no_counter,
            )
        });
    }
    let Some(shield_before) = w.we(me).hit_points.as_ref().map(|hp| hp.shield) else {
        return DamageResult::NOTHING;
    };
    let result = with_hit_points(w, me, |w, hp| {
        let heard = heard.map(|h| h as &mut dyn FnMut(&mut BattleWorld));
        let mut queries =
            damage_queries_full(w, me, passes_hidden, dealer, true, heard, cause, false, no_counter);
        damage_application::damage(hp, damage, dedupe_id, direction_x, direction_y, &mut queries)
    })
    .expect("hit points checked above");
    shield_hit(w, me, damage, shield_before, cause);
    w.we_mut(me).refresh_hit_points();
    crate::trace!(w, "HitpointComp_takeHit", w.base_id(me), damage, result.applied, dealer.map(|d| w.base_id(d)), result.died);
    result
}

pub fn take_reflected_damage(
    w: &mut BattleWorld,
    me: EntityRef,
    reflecting: EntityRef,
    damage: i32,
    direction_x: i32,
    direction_y: i32,
) -> DamageResult {
    if let Some(primary) = w.pool_king(me) {
        return take_reflected_damage(w, primary, reflecting, damage, direction_x, direction_y);
    }
    let Some(shield_before) = w.we(me).hit_points.as_ref().map(|hp| hp.shield) else {
        return DamageResult::NOTHING;
    };
    let source = w.we(reflecting);
    // 17.456 queues the reflect as a hit sourced by the reflector (HitpointComp_applyHit 0x12fd494), and
    // HitpointComp_takeHit 0x12fd0dc scales every hit by its source's buffs.
    let scaled = client_17_456::plays(w.records().tables().version());
    if !scaled && (source.buffs.damage_percent() != 100 || source.buffs.crown_tower_damage_percent() != 100) {
        crate::refuse!(
            "a reflected attack from {} on {}, whose buffs scale its damage, is not modelled",
            source.name(),
            w.we(me).name()
        );
    }
    let crown_tower = w.we(me).target_view.crown_tower_target;
    let result = with_hit_points(w, me, |w, hp| {
        let mut queries = ReflectedDamageHost { w, me, reflecting, crown_tower, scaled };
        damage_application::damage(hp, damage, 0, direction_x, direction_y, &mut queries)
    })
    .expect("hit points checked above");
    shield_hit(w, me, damage, shield_before, Some(reflecting));
    w.we_mut(me).refresh_hit_points();
    result
}

/// The anonymous DamageQueries of `takeReflectedDamage` (:517).
pub struct ReflectedDamageHost<'a> {
    pub w: &'a mut BattleWorld,
    pub me: EntityRef,
    pub reflecting: EntityRef,
    pub crown_tower: bool,
    pub scaled: bool,
}

impl DamageQueries for ReflectedDamageHost<'_> {
    fn crown_tower_target(&self) -> bool {
        self.crown_tower
    }

    fn attacker_damage_percent(&self) -> i32 {
        if self.scaled { self.w.we(self.reflecting).buffs.damage_percent() } else { 100 }
    }

    fn attacker_crown_tower_percent(&self) -> i32 {
        if self.scaled { self.w.we(self.reflecting).buffs.crown_tower_damage_percent() } else { 100 }
    }

    fn damage_forbidden(&self) -> bool {
        damage_forbidden(self.w, self.me)
    }

    fn modify_damage(&mut self, amount: i32) -> i32 {
        buff_component::damage_reduction(self.w, self.me, amount)
    }

    fn hit_counted(&mut self) {
        count_hit(self.w, self.reflecting, self.me, true);
    }

    fn hit_applied(&mut self) {
        self.w.hits.doom_zeroed(self.me);
    }

    fn hit_points_taken(&mut self, _amount: i32) {
        schedule_damage_taken(self.w, self.me, Some(self.reflecting), true);
    }

    fn unkillable(&self) -> bool {
        unkillable(self.w, self.me)
    }
}

pub fn refuse_reflect(w: &BattleWorld, me: EntityRef, hit: &str) {
    let e = w.we(me);
    if e.data.reflected_attack_buff.is_some() {
        crate::refuse!("{} reflects and takes {}, whose reflect is not modelled", e.name(), hit);
    }
}

pub fn reflect_once(w: &mut BattleWorld, me: EntityRef, struck: EntityRef) -> bool {
    let s = w.we(struck);
    let key = i64::from(s.attack_count).wrapping_shl(32) | (i64::from(s.base.id()) & 0xffff_ffff);
    let e = w.we_mut(me);
    if e.reflected_keys.contains(&key) {
        return false;
    }
    e.reflected_keys.push(key);
    true
}

pub fn death_switches(w: &mut BattleWorld, me: EntityRef) {
    match w.slot(me) {
        Slot::Character(_) => character_entity::death_switches(w, me),
        _ => death_switches_base(w, me),
    }
}

pub fn death_switches_base(_w: &mut BattleWorld, _me: EntityRef) {}

pub fn register_candidates(w: &mut BattleWorld, me: EntityRef, present: &[EntityRef]) {
    let enemy = opposing(w.we(me).side());
    // Gotcha: the 2v2 KingTowerMiddle is a tower slot but no crown tower, so never a tower candidate.
    let enemy_tower = |w: &BattleWorld, e: EntityRef| {
        w.as_tower(e).is_some_and(|t| team(t.side()) == enemy && t.entity.view.crown_tower)
    };
    if !w.we(me).towers_registered && present.iter().any(|&e| enemy_tower(w, e)) {
        w.we_mut(me).towers_registered = true;
        for &entity in present {
            if !enemy_tower(w, entity) {
                continue;
            }
            let king = w.tower(entity).data().king;
            let selection = &mut w.we_mut(me).selection;
            if king {
                // The king fills the side's tower slot: it seeds the selection and is no candidate.
                selection.register(entity);
                if selection.seed.is_none() {
                    selection.seed = Some(entity);
                } else if selection.partner_seed.is_none() {
                    selection.partner_seed = Some(entity);
                }
            } else {
                selection.register_tower(entity);
            }
        }
    }
    for &entity in present {
        let selection = &mut w.we_mut(me).selection;
        if selection.view(entity).is_none() {
            selection.register(entity);
        }
    }
}

pub fn register_candidates_pass(
    w: &mut BattleWorld,
    me: EntityRef,
    present: &[EntityRef],
    arrivals: &[EntityRef],
    pass: i32,
) {
    let e = w.we(me);
    let holds_last_list = e.candidates_pass == pass - 1 && e.towers_registered;
    register_candidates(w, me, if holds_last_list { arrivals } else { present });
    w.we_mut(me).candidates_pass = pass;
}

pub fn forget(w: &mut BattleWorld, me: EntityRef, departed: EntityRef) {
    let e = w.we_mut(me);
    e.selection.unregister(&mut e.targeting, departed);
}
