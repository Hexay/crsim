//! The row action kinds whose own columns are a `Columns` record (WarpCharacter's `Flight` too); a
//! record's components render at depth d-1, so a filter, cone or action among them is its class name.

use super::super::records::supplier;
use super::{EventValue, G, b, i, ints, l, named, os, s, strs};
use crate::battle::action::battle_action::Action;

const FILTER: &str = "GameObjectFilter";

fn filters(n: usize) -> EventValue {
    EventValue::List(vec![s(FILTER); n])
}

pub(super) fn own_columns(g: G, action: &Action) -> Vec<(&'static str, EventValue)> {
    let columns = match action {
        Action::BlowdartDamage(a) => g.rec("BlowdartDamage$Columns", |_| {
            let c = &a.columns;
            vec![
                ("controller", s(&c.controller)),
                ("crownDamageMultiplier", i(c.crown_damage_multiplier)),
                ("crownTowerDurationMs", i(c.crown_tower_duration_ms)),
                ("damageList", ints(&c.damage_list)),
                ("durationMs", i(c.duration_ms)),
                ("hitSpeedMs", i(c.hit_speed_ms)),
            ]
        }),
        Action::AttackChain(a) => g.rec("AttackChain$Columns", |_| {
            let c = &a.columns;
            vec![
                ("chainCompleteIf", supplier(&c.chain_complete_if)),
                ("chainCount", i(c.chain_count)),
                ("chainPhaseBuff", os(c.chain_phase_buff.as_deref())),
                ("cone", named(c.cone.is_some(), "ConeShape")),
                ("filter", s(FILTER)),
                ("maxDurationMs", i(c.max_duration_ms)),
                ("onChainBegan", os(c.on_chain_began.as_deref())),
                ("onChainComplete", os(c.on_chain_complete.as_deref())),
                ("onFinishedAction", os(c.on_finished_action.as_deref())),
                ("onReachTarget", os(c.on_reach_target.as_deref())),
                ("onTargetDied", os(c.on_target_died.as_deref())),
                ("pauseIfAttackSpeedZero", b(c.pause_if_attack_speed_zero)),
                ("resetTargetAfterReach", b(c.reset_target_after_reach)),
                ("resolver", s(&c.resolver)),
                ("stopMovementWhenAtTarget", b(c.stop_movement_when_at_target)),
                ("strategies", strs(&c.strategies)),
            ]
        }),
        Action::BarbBarrelHeroReRoll(a) => g.rec("BarbBarrelHeroReRoll$Columns", |g| {
            let c = &a.columns;
            vec![
                ("deployDurationMs", i(c.deploy_duration_ms)),
                ("offsetY", i(c.offset_y)),
                ("onDeflectedAction", g.act(c.on_deflected_action)),
                ("onReRollEndAction", g.act(c.on_re_roll_end_action)),
                ("onReRollStartAction", g.act(c.on_re_roll_start_action)),
                ("reRollProjectile", s(&c.re_roll_projectile)),
                ("rollingTags", l(c.rolling_tags)),
                ("spawnDelayMs", i(c.spawn_delay_ms)),
            ]
        }),
        Action::BlowdartController(a) => g.rec("BlowdartController$Columns", |_| {
            let c = &a.columns;
            vec![
                ("aeoList", strs(&c.aeo_list)),
                ("crownTowerDurationMs", i(c.crown_tower_duration_ms)),
                ("durationMs", i(c.duration_ms)),
                ("maxStacks", i(c.max_stacks)),
                ("spawnIntervalMs", i(c.spawn_interval_ms)),
                ("stackAmountChecks", ints(&c.stack_amount_checks)),
            ]
        }),
        Action::BossBanditAbility(a) => g.rec("BossBanditAbility$Columns", |g| {
            let c = &a.columns;
            vec![
                ("lockDelayMs", i(c.lock_delay_ms)),
                ("releaseLockDelayMs", i(c.release_lock_delay_ms)),
                ("waitForDashToFinish", b(c.wait_for_dash_to_finish)),
                ("warpAction", g.act(Some(c.warp_action))),
                ("warpDelayMs", i(c.warp_delay_ms)),
            ]
        }),
        Action::CaptureCharacter(a) => g.rec("CaptureCharacter$Columns", |_| {
            let c = &a.columns;
            vec![
                ("actionOnCapturedObject", os(c.action_on_captured_object.as_deref())),
                ("buffDuringCapture", os(c.buff_during_capture.as_deref())),
                ("captureCooldownMs", i(c.capture_cooldown_ms)),
                ("captureDragTimeMs", i(c.capture_drag_time_ms)),
                ("capturePriority", i(c.capture_priority)),
                ("captureRadius", i(c.capture_radius)),
                ("damagePerHit", i(c.damage_per_hit)),
                ("dragDelayMs", i(c.drag_delay_ms)),
                ("heightModifier", i(c.height_modifier)),
                ("heightModifierCap", i(c.height_modifier_cap)),
                ("hideAction", os(c.hide_action.as_deref())),
                ("hideDistance", i(c.hide_distance)),
                ("hitFrequencyMs", i(c.hit_frequency_ms)),
                ("numberOfUnitsToCapture", i(c.number_of_units_to_capture)),
                ("onCaptureAction", os(c.on_capture_action.as_deref())),
                ("onFirstCaptureAction", os(c.on_first_capture_action.as_deref())),
                ("pullCenterOffsetX", i(c.pull_center_offset_x)),
                ("pullCenterOffsetY", i(c.pull_center_offset_y)),
                ("targetFilter", s(FILTER)),
                ("timePausedWhenGrabbingMs", i(c.time_paused_when_grabbing_ms)),
            ]
        }),
        Action::ChainProjectileAttack(a) => g.rec("ChainProjectileAttack$Columns", |_| {
            let c = &a.columns;
            vec![
                ("chainDelaysMs", ints(&c.chain_delays_ms)),
                ("chainRange", i(c.chain_range)),
                ("chainTargets", filters(c.chain_targets.len())),
                ("deprioritizeRepeatTargets", b(c.deprioritize_repeat_targets)),
                ("maxChainLength", i(c.max_chain_length)),
                ("maxRemembered", i(c.max_remembered)),
                ("maxTimeMs", i(c.max_time_ms)),
                ("projectiles", strs(&c.projectiles)),
                ("repeatTargets", b(c.repeat_targets)),
            ]
        }),
        Action::Counter(a) => g.rec("Counter$Columns", |g| {
            let c = &a.columns;
            vec![
                ("attackerRangeThreshold", i(c.attacker_range_threshold)),
                ("cooldownMs", i(c.cooldown_ms)),
                ("counterFlying", b(c.counter_flying)),
                ("damageKey", i(c.damage_key)),
                ("defenseScalar", i(c.defense_scalar)),
                ("deployActive", b(c.deploy_active)),
                ("durationMs", i(c.duration_ms)),
                ("includedFilter", named(c.included_filter.is_some(), FILTER)),
                ("instigatorAction", g.act(c.instigator_action)),
                ("selfAction", g.act(c.self_action)),
                ("triggerCount", i(c.trigger_count)),
            ]
        }),
        Action::DamagingPushBack(a) => g.rec("DamagingPushBack$Columns", |_| {
            let c = &a.columns;
            vec![
                ("continuousPushBack", b(c.continuous_push_back)),
                ("distanceProportionalPush", b(c.distance_proportional_push)),
                ("gameObjectFilter", s(FILTER)),
                ("noCounter", b(c.no_counter)),
                ("pushBackDamage", i(c.push_back_damage)),
                ("pushBackRadius", i(c.push_back_radius)),
                ("pushBackStrength", i(c.push_back_strength)),
                ("pushFilter", s(FILTER)),
                ("pushRadiusDirectionalOffset", i(c.push_radius_directional_offset)),
                ("pushToSide", b(c.push_to_side)),
            ]
        }),
        Action::DashingAttackChain(a) => g.rec("DashingAttackChain$Columns", |_| {
            let c = &a.columns;
            vec![
                ("cone", named(c.cone.is_some(), "ConeShape")),
                ("dashCount", i(c.dash_count)),
                ("filter", s(FILTER)),
                ("resolver", s(&c.resolver)),
                ("strategies", strs(&c.strategies)),
            ]
        }),
        Action::DoPushbackFromInstigator(a) => g.rec("DoPushbackFromInstigator$Columns", |_| {
            let c = &a.columns;
            vec![
                ("attack", b(c.attack)),
                ("delayMs", i(c.delay_ms)),
                ("directionalOffset", i(c.directional_offset)),
                ("disallowTags", l(c.disallow_tags)),
                ("failureOnInstigator", os(c.failure_on_instigator.as_deref())),
                ("forced", b(c.forced)),
                ("invisible", b(c.invisible)),
                ("proportional", b(c.proportional)),
                ("resetAvoidance", b(c.reset_avoidance)),
                ("resetIfStronger", b(c.reset_if_stronger)),
                ("strength", i(c.strength)),
                ("successAction", os(c.success_action.as_deref())),
                ("successOnInstigator", os(c.success_on_instigator.as_deref())),
            ]
        }),
        _ => return super::more_columns::own_columns(g, action),
    };
    vec![("columns", columns)]
}
