//! The BossBanditAbility, SetIndicatorOnTarget and
//! RunOnResolvedObjects hosts (`boss_bandit_*`, `mark_*`, `resolved_*`; their accessors only
//! return the host), the riders' runs and the warp. Split: capture_hosts.rs holds the capture and shape hosts.

use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_owner::name_of;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_run::Run;
use crate::battle::action::battle_action::Action;
use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::target_locks::TargetLocks;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_spawns;
use crate::battle::unit::mark_candidate::MarkCandidate;
use crate::battle::unit::tower_entity;
use crate::battle::unit::warp_run::WarpRun;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::math::fixed_math;

use crate::battle::unit::world_entity::build_action;

use super::{CharacterEntity, following_slot};

impl CharacterEntity {
    pub fn raise_warp_tags(&mut self, tags: i64) {
        let view = &mut self.entity.view;
        view.pending_flags |= tags;
    }

    pub fn warp_to(&mut self, x: i32, y: i32) {
        self.entity.view.x = x;
        self.entity.view.y = y;
    }

    /// No movement means a unit without grid state.
    pub fn reset_route(&mut self) {
        let Some(unit) = &mut self.unit else {
            return;
        };
        let movement = &mut unit.movement;
        movement.route.clear();
        movement.route_leads_away = 0;
    }

    pub fn reset_target_after_warp(&mut self) {
        self.entity.targeting.reference = None;
        self.entity.targeting.kept_by_pending_damage_check = false;
    }
}

pub fn boss_bandit_tick(w: &BattleWorld, _me: EntityRef) -> i32 {
    w.tick()
}

pub fn boss_bandit_id(w: &BattleWorld, me: EntityRef) -> i32 {
    w.base_id(me)
}

pub fn boss_bandit_locks(w: &mut BattleWorld, _me: EntityRef) -> &mut TargetLocks {
    w.locks()
}

pub fn boss_bandit_state(w: &BattleWorld, me: EntityRef) -> i32 {
    w.we(me).view.state
}

#[allow(clippy::too_many_arguments)]
pub fn boss_bandit_started(
    w: &mut BattleWorld,
    me: EntityRef,
    row: ActionRef,
    phase: i32,
    warp_tick: i32,
    lock_tick: i32,
    requests: &[bool],
) {
    let (tick, id, name) = (w.tick(), w.base_id(me), name_of(w, row));
    w.events.boss_bandit_ability_started(tick, id, &name, phase, warp_tick, lock_tick, requests);
}

pub fn boss_bandit_stepped(w: &mut BattleWorld, me: EntityRef, locked: bool, release_ms: i32, calls: &[String]) {
    let (tick, id) = (w.tick(), w.base_id(me));
    w.events.boss_bandit_ability_stepped(tick, id, locked, release_ms, calls);
}

pub fn ready_champion_ability(w: &mut BattleWorld, me: EntityRef, action: ActionRef) {
    let slot = following_slot(w, me);
    let force_cooldown = matches!(
        w.tree(action.tree).get(action.id),
        Action::ReadyChampionAbility(a) if a.force_cooldown
    );
    if slot != 0 && force_cooldown {
        let side = w.we(me).side();
        let king = w.king_tower(side).expect("a following slot is its king's");
        tower_entity::champion_slot_mut(w, king, slot)
            .expect("the king's following slot")
            .force_cooldown();
    }
}

pub fn mark_candidates(
    w: &mut BattleWorld,
    me: EntityRef,
    action: ActionRef,
    filter: &GameObjectFilter,
) -> Vec<MarkCandidate> {
    let action_name = name_of(w, action);
    let team = w.we(me).side() & 1;
    let row_name = w.we(me).data.name.clone();
    let mut out = Vec::new();
    for entity in w.resolver_candidates(filter, team, &row_name, &action_name) {
        out.push(MarkCandidate::new(entity, action_name.clone()));
    }
    out
}

pub fn mark_x(w: &BattleWorld, me: EntityRef) -> i32 {
    w.we(me).view.x
}

pub fn mark_y(w: &BattleWorld, me: EntityRef) -> i32 {
    w.we(me).view.y
}

pub fn mark_ability_cooldown_ms(w: &mut BattleWorld, me: EntityRef) -> i32 {
    w.champion_cooldown_ms(me)
}

pub fn mark_state(w: &BattleWorld, me: EntityRef) -> i32 {
    w.we(me).view.state
}

pub fn mark_ability_pending(w: &BattleWorld, me: EntityRef) -> bool {
    w.ch(me).ability_pending()
}

pub fn mark_ability_warning_countdown(w: &BattleWorld, me: EntityRef) -> i32 {
    w.ch(me).ability_warning_countdown()
}

pub fn resolved_team(w: &BattleWorld, me: EntityRef) -> i32 {
    w.we(me).side() & 1
}

pub fn resolved_row_name(w: &BattleWorld, me: EntityRef) -> String {
    w.we(me).data.name.clone()
}

pub fn resolved_heading(w: &BattleWorld, me: EntityRef) -> i32 {
    let view = &w.we(me).view;
    fixed_math::angle_of_vector(view.dir_x, view.dir_y)
}

pub fn resolved_x(w: &BattleWorld, me: EntityRef) -> i32 {
    w.we(me).view.x
}

pub fn resolved_y(w: &BattleWorld, me: EntityRef) -> i32 {
    w.we(me).view.y
}

/// The owner `w.binding` binds.
pub fn resolved_owner_binding(_w: &BattleWorld, me: EntityRef) -> EntityRef {
    me
}

pub fn resolved_owner_holder(w: &mut BattleWorld, me: EntityRef) -> EntityRef {
    action_holder::holder_mut(w, me);
    me
}

pub fn run_on_attached(w: &mut BattleWorld, me: EntityRef, _action: ActionRef, action_to_run: &str, instigator: Option<EntityRef>) {
    for rider in w.ch(me).riders.clone() {
        let built = build_action(w, rider, action_to_run);
        action_holder::holder_mut(w, rider);
        action_holder::schedule_caused(w, rider, built, OWN_DELAY, false, instigator);
    }
}

pub fn warp(w: &mut BattleWorld, me: EntityRef, action: ActionRef, phase: i32) {
    character_spawns::warp(w, me, action, phase);
}

/// A refusal of a candidate not in the battle cannot arise: every candidate is a MarkCandidate.
#[allow(clippy::too_many_arguments)]
pub fn launch_warp(
    w: &mut BattleWorld,
    me: EntityRef,
    hand_over: ActionRef,
    warp_row: Option<&str>,
    target: Option<&MarkCandidate>,
    last_x: i32,
    last_y: i32,
) -> ActionInstance {
    let Some(warp_row) = warp_row else {
        crate::refuse!("{} is re-triggered with no warp to launch, not modelled", name_of(w, hand_over));
    };
    let built = build_action(w, me, warp_row);
    let flying = matches!(
        w.tree(built.tree).get(built.id),
        Action::WarpCharacter(warp) if warp.flight.is_some()
    );
    if !flying {
        crate::refuse!(
            "{} launches {}, which is not a flying warp, not modelled",
            name_of(w, hand_over),
            warp_row
        );
    }
    let entity = target.map(|candidate| candidate.entity);
    let run = WarpRun::new(w, built, me, entity, last_x, last_y);
    ActionInstance::new(w, built, Run::WarpRun(Box::new(run)))
}
