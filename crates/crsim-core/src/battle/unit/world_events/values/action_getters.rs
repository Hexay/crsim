//! The fields each row action kind adds to its `row`, as a row action renders at depth 2.
//! Split: action_getters/{columns,more_columns}.rs hold the kinds whose field is a `Columns` record.

mod columns;
mod more_columns;

use super::records::class_name;
use super::{EventValue, b, i, ints, l, os, s, strs};
use crate::battle::action::battle_action::{Action, ActionId, ActionTree};

/// The depth a getter's value renders at and the tree naming its actions.
#[derive(Clone, Copy)]
pub(super) struct G<'a> {
    pub tree: &'a ActionTree,
    pub d: i32,
}

/// An action class's simple name as the log writes it (a nested class keeps `Outer$`).
pub(super) fn log_name(class: &str) -> String {
    match class {
        "GhostEvoSummon" => "GhostEvo$Summon".to_owned(),
        _ => class.to_owned(),
    }
}

impl G<'_> {
    fn below(self) -> Self {
        G { d: self.d - 1, ..self }
    }

    fn class(self, id: ActionId) -> String {
        log_name(&class_name(self.tree.get(id)))
    }

    /// A BattleAction: its class name at depth 0, else its fields (`row` then as `ActionRow`).
    fn act(self, id: Option<ActionId>) -> EventValue {
        let Some(id) = id else { return EventValue::Null };
        if self.d <= 0 {
            return s(&self.class(id));
        }
        let node = self.tree.get(id);
        let class = class_name(node);
        if node.row().is_none() || self.d > 1 {
            crate::refuse!("rendering the {class} action as a nested event argument is not modelled");
        }
        let mut fields = own_getters(self.below(), node);
        fields.push(("row", s("ActionRow")));
        EventValue::obj(fields)
    }

    /// A `List<BattleAction>`: its elements at depth d-1 (always class names here).
    fn acts(self, ids: &[ActionId]) -> EventValue {
        EventValue::List(ids.iter().map(|&id| self.below().act(Some(id))).collect())
    }

    /// A record: its simple name at depth 0, else its components at depth d-1.
    fn rec(self, name: &str, fields: impl FnOnce(Self) -> Vec<(&'static str, EventValue)>) -> EventValue {
        if self.d <= 0 { s(name) } else { EventValue::obj(fields(self.below())) }
    }
}

/// An engine object other than an action or record, e.g. a GameObjectFilter: its class name below depth 1.
fn named(present: bool, class: &str) -> EventValue {
    if present { s(class) } else { EventValue::Null }
}

/// The class's own getters, rendered at `g.d` (1 for an event argument's action).
pub(super) fn own_getters(g: G, action: &Action) -> Vec<(&'static str, EventValue)> {
    match action {
        Action::Clone(a) => vec![("cloneDurationMs", i(a.clone_duration_ms))],
        Action::Taunt(a) => vec![
            ("allowBuildingRetargeting", b(a.allow_building_retargeting)),
            ("crownTowerBuff", os(a.crown_tower_buff.as_deref())),
            ("crownTowerDurationMs", i(a.crown_tower_duration_ms)),
            ("falloffDelayMs", i(a.falloff_delay_ms)),
            ("invalidDurationMs", i(a.invalid_duration_ms)),
            ("invalidTargetBuff", os(a.invalid_target_buff.as_deref())),
            ("removeBuffOnDeath", b(a.remove_buff_on_death)),
            ("resetOnExpiration", b(a.reset_on_expiration)),
            ("resetsOnDistance", b(a.resets_on_distance)),
            ("validDurationMs", i(a.valid_duration_ms)),
            ("validTargetBuff", os(a.valid_target_buff.as_deref())),
        ],
        Action::AirToGround(a) => vec![
            ("allowIsGroundTagOnIdle", b(a.allow_is_ground_tag_on_idle)),
            ("cloneTriggersLandingActions", b(a.clone_triggers_landing_actions)),
            ("onGround", g.act(a.on_ground)),
            ("resetPathAtEnd", b(a.reset_path_at_end)),
            ("totalDurationMs", i(a.total_duration_ms)),
            ("transitionDurationMs", i(a.transition_duration_ms)),
        ],
        Action::AliveTimer(a) => vec![
            ("actions", g.acts(&a.actions)),
            ("agesMs", ints(&a.ages_ms)),
            ("allowRepeat", b(a.allow_repeat)),
        ],
        Action::BlowdartDartSelect(a) => vec![
            ("controller", g.act(Some(a.controller))),
            ("specialProjectile", s(&a.special_projectile)),
        ],
        Action::CannonBarrage(a) => vec![
            ("absoluteHorizontalOffsets", ints(&a.absolute_horizontal_offsets)),
            ("areaEffects", strs(&a.area_effects)),
            ("verticalOffsets", ints(&a.vertical_offsets)),
        ],
        Action::CannonProjectileSpawn(a) => vec![("height", i(a.height)), ("projectile", s(&a.projectile))],
        Action::CardDeployListener(a) => vec![
            ("cardGroup", s(&a.card_group)),
            ("elixirCost", i(a.elixir_cost)),
            ("evaluateDeployedCard", b(a.evaluate_deployed_card)),
            ("onActivateAction", os(a.on_activate_action.as_deref())),
        ],
        Action::ChampionAbility(a) => vec![("allowDynamicReassignments", b(a.allow_dynamic_reassignments))],
        Action::CreateParallelProjectiles(a) => vec![
            ("count", i(a.count)),
            ("distance", i(a.distance)),
            ("projectile", os(a.projectile.as_deref())),
        ],
        Action::ExecutionerEvoProjectile(a) => vec![
            ("damage", i(a.damage)),
            ("firstStrongHitPushback", i(a.first_strong_hit_pushback)),
            ("strongDamage", i(a.strong_damage)),
            ("strongDamageRange", i(a.strong_damage_range)),
            ("strongHitAction", g.act(a.strong_hit_action)),
        ],
        Action::GroundToAir(a) => vec![
            ("flyingHeight", i(a.flying_height)),
            ("onAirTags", l(a.on_air_tags)),
            ("onFlyHeightReached", g.act(a.on_fly_height_reached)),
            ("onGround", g.act(a.on_ground)),
            ("onStartDescending", g.act(a.on_start_descending)),
            ("resetPathInAir", b(a.reset_path_in_air)),
            ("resetPathWhenBackToGround", b(a.reset_path_when_back_to_ground)),
            ("toAirTags", l(a.to_air_tags)),
            ("toGroundTags", l(a.to_ground_tags)),
            ("totalDurationMs", i(a.total_duration_ms)),
            ("transitionDurationMs", i(a.transition_duration_ms)),
        ],
        Action::Hide(a) => vec![("durationMs", i(a.duration_ms)), ("stopWhenHiderDies", b(a.stop_when_hider_dies))],
        Action::InertAction(a) => vec![("lasting", b(a.lasting))],
        Action::Knockback(a) => vec![
            ("durationMs", i(a.duration_ms)),
            ("height", i(a.height)),
            ("landingAction", os(a.landing_action.as_deref())),
            ("passInstigator", b(a.pass_instigator)),
        ],
        Action::MegaKnightUppercut(a) => vec![
            ("actionOnTargets", g.act(a.action_on_targets)),
            ("dashFollowUpDelayMs", i(a.dash_follow_up_delay_ms)),
            ("distanceProportionalPush", b(a.distance_proportional_push)),
            ("lockTargetAfterUppercut", b(a.lock_target_after_uppercut)),
            ("onlyRunActionOnPushback", b(a.only_run_action_on_pushback)),
            ("pushBackStrength", i(a.push_back_strength)),
            ("pushRadiusDirectionalOffset", i(a.push_radius_directional_offset)),
            ("resetAvoidanceAtPushback", b(a.reset_avoidance_at_pushback)),
            ("resetPushbackIfStronger", b(a.reset_pushback_if_stronger)),
        ],
        Action::MirroredExtraSpell(a) => vec![("projectile", s(&a.projectile))],
        Action::OverrideAbilityButtonState(a) => vec![
            ("champion", s(&a.champion)),
            ("persistent", b(a.persistent)),
            ("resetCharges", b(a.reset_charges)),
            ("state", i(a.state)),
        ],
        Action::ReadyChampionAbility(a) => vec![("forceCooldown", b(a.force_cooldown))],
        Action::RunActionOnInstigatorDeath(a) => vec![("actionToRun", g.act(Some(a.action_to_run)))],
        Action::RunActionOnTroopDestroyed(a) => vec![("actionToRun", g.act(a.action_to_run))],
        Action::SoulDrain(a) => vec![("flightMs", i(a.flight_ms)), ("onTargetReached", g.act(a.on_target_reached))],
        Action::SpawnResetableAreaEffect(a) => vec![
            ("areaEffect", s(&a.area_effect)),
            ("offsetX", i(a.offset_x)),
            ("offsetY", i(a.offset_y)),
            ("stayAliveAfterParentDiesMs", i(a.stay_alive_after_parent_dies_ms)),
        ],
        _ => columns::own_columns(g, action),
    }
}
