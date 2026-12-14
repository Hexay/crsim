//! Berserk, buff on damage, the hit and charge hooks and the
//! area damage.

use crate::battle::action::action_holder;
use crate::battle::action::battle_action::Action;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::battle::unit::character_entity;
use crate::battle::unit::combat_gate::WorldViews;
use crate::battle::unit::world_events::values;
use crate::pathfinding::combat::area_damage::{self, Area, Queries as AreaQueries};
use crate::pathfinding::combat::damage_result::DamageResult;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::target::hit_queries::NO_CHARGE;
use crate::pathfinding::target::targeting_config::TargetingConfig;
use crate::pathfinding::target::targeting_state::TargetingState;
use crate::pathfinding::target::validator_queries::StandardValidatorQueries;

use super::passed_by_area_collection;

/// Takes the entity's targeting out of its slot for a call that also reads the arena.
/// Gotcha: the arena's views do not reach the taken-out targeting while `f` runs.
pub(crate) fn with_targeting<R>(
    w: &mut BattleWorld,
    me: EntityRef,
    f: impl FnOnce(&mut BattleWorld, &mut TargetingState) -> R,
) -> R {
    let placeholder = TargetingState::new(EntityRef(u32::MAX), TargetingConfig::default());
    let mut t = std::mem::replace(&mut w.we_mut(me).targeting, placeholder);
    let result = f(w, &mut t);
    w.we_mut(me).targeting = t;
    result
}

pub(super) fn berserking(w: &BattleWorld, me: EntityRef) -> bool {
    let Some(holder) = listed_holder(w, me) else {
        return false;
    };
    for instance in &holder.running {
        let tree = w.tree(instance.action.tree);
        if matches!(tree.get(instance.action.id), Action::Berserk(_)) {
            return true;
        }
    }
    false
}

pub(super) fn buff_on_damage(w: &mut BattleWorld, me: EntityRef, target: Option<EntityRef>) {
    let e = w.we(me);
    if e.data.may_buff_on_damage() && target.is_none() {
        crate::refuse!("{} applies its BuffOnDamage with a hit on nothing, not modelled", e.name());
    }
}

macro_rules! dispatch_unit {
    ($name:ident, $base:ident, $method:literal, $line:literal) => {
        #[doc = concat!("WorldEntity.", $method, " (dispatch; CharacterEntity overrides)")]
        pub fn $name(w: &mut BattleWorld, me: EntityRef) {
            match w.slot(me) {
                Slot::Character(_) => character_entity::$name(w, me),
                _ => $base(w, me),
            }
        }
    };
}

dispatch_unit!(hit_allowed, hit_allowed_base, "hitAllowed", "1068");
dispatch_unit!(hit_ended, hit_ended_base, "hitEnded", "1073");
dispatch_unit!(refuse_hit, refuse_hit_base, "refuseHit", "1078");
dispatch_unit!(reset_charge, reset_charge_base, "resetCharge", "1093");

pub fn hit_allowed_base(_w: &mut BattleWorld, _me: EntityRef) {}

pub fn hit_ended_base(_w: &mut BattleWorld, _me: EntityRef) {}

pub fn refuse_hit_base(_w: &mut BattleWorld, _me: EntityRef) {}

pub fn charge_progress(w: &BattleWorld, me: EntityRef) -> i32 {
    match w.slot(me) {
        Slot::Character(_) => character_entity::charge_progress(w, me),
        _ => charge_progress_base(w, me),
    }
}

pub fn charge_progress_base(_w: &BattleWorld, _me: EntityRef) -> i32 {
    NO_CHARGE
}

pub fn charged_damage(w: &BattleWorld, me: EntityRef) -> i32 {
    match w.slot(me) {
        Slot::Character(_) => character_entity::charged_damage(w, me),
        _ => charged_damage_base(w, me),
    }
}

pub fn charged_damage_base(w: &BattleWorld, me: EntityRef) -> i32 {
    w.we(me).attack_damage()
}

pub fn reset_charge_base(_w: &mut BattleWorld, _me: EntityRef) {}

#[allow(clippy::too_many_arguments)]
pub(super) fn damage_area(
    w: &mut BattleWorld,
    me: EntityRef,
    targeting: &TargetingState,
    x: i32,
    y: i32,
    radius: i32,
    damage: i32,
    tower_damage: i32,
    hit_id: i32,
) {
    let entities = w.present();
    let area = Area::new(x, y, radius, damage, tower_damage, hit_id, 0, false, true, true, false);
    let outcome = area_damage::damage(
        &mut WorldViews::new(w),
        targeting,
        &entities,
        &area,
        &StandardValidatorQueries,
        &mut AreaHost { me },
    );
    let rendered = values::outcome(w, &outcome);
    w.events.area_damaged(w.tick, w.base_id(me), &area, rendered);
}

/// The anonymous AreaDamage.Queries of `damageArea` (:1111).
pub struct AreaHost {
    pub me: EntityRef,
}

impl<'a, 'p> AreaQueries<WorldViews<'a, 'p>> for AreaHost {
    fn untouchable(&self, w: &WorldViews<'a, 'p>, victim: EntityRef) -> bool {
        // The victim's view is its entity: its world handle is `victim` itself.
        passed_by_area_collection(w.w, victim)
    }

    fn damage(&mut self, w: &mut WorldViews<'a, 'p>, victim: EntityRef, dealt: i32, id: i32) -> DamageResult {
        w.w.hits.deal_area_damage(self.me, victim, dealt, id)
    }
}

/// The holder whose runs hear the entity's hits: none without one, and none for a king tower.
pub(super) fn listed_holder(w: &BattleWorld, me: EntityRef) -> Option<&action_holder::ActionHolder> {
    let e = w.we(me);
    if e.data.king {
        return None;
    }
    e.action_holder.as_ref()
}
