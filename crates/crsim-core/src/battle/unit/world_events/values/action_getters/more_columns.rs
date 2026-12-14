//! The rest of the `Columns`-record classes (see columns.rs), WarpCharacter's `Flight` among them.

use super::{EventValue, G, b, i, ints, l, named, os, s, strs};
use crate::battle::action::battle_action::Action;

const FILTER: &str = "GameObjectFilter";

pub(super) fn own_columns(g: G, action: &Action) -> Vec<(&'static str, EventValue)> {
    let columns = match action {
        Action::GhostEvo(a) => g.rec("GhostEvo$Columns", |g| {
            let c = &a.columns;
            vec![
                ("damageArea", os(c.damage_area.as_deref())),
                ("damageAreaDelayMs", i(c.damage_area_delay_ms)),
                ("leftArea", os(c.left_area.as_deref())),
                ("rightArea", os(c.right_area.as_deref())),
                ("summon", g.act(Some(c.summon))),
                ("summonDistance", i(c.summon_distance)),
            ]
        }),
        Action::GoblinDrillEvoRelocate(a) => g.rec("GoblinDrillEvoRelocate$Columns", |g| {
            let c = &a.columns;
            vec![
                ("distanceBased", b(c.distance_based)),
                ("firstAppearAction", g.act(c.first_appear_action)),
                ("hideActions", g.acts(&c.hide_actions)),
                ("hideHpThresholds", ints(&c.hide_hp_thresholds)),
                ("hideTimeMs", i(c.hide_time_ms)),
                ("reappearActions", g.acts(&c.reappear_actions)),
                ("stepsToMove", i(c.steps_to_move)),
            ]
        }),
        Action::GoblinsteinAbility(a) => g.rec("GoblinsteinAbility$Columns", |_| {
            let c = &a.columns;
            vec![
                ("deathAreaEffect", os(c.death_area_effect.as_deref())),
                ("onTetherActivationAction", os(c.on_tether_activation_action.as_deref())),
                (
                    "onTetherActivationActionOnConnectedUnit",
                    os(c.on_tether_activation_action_on_connected_unit.as_deref()),
                ),
                ("tetherCrownTowerDamage", i(c.tether_crown_tower_damage)),
                ("tetherDamage", i(c.tether_damage)),
                ("tetherDamageTargets", named(c.tether_damage_targets.is_some(), FILTER)),
                ("tetherDurationMs", i(c.tether_duration_ms)),
                ("tetherHitAction", os(c.tether_hit_action.as_deref())),
                ("tetherHitActionIntervalMs", i(c.tether_hit_action_interval_ms)),
                ("tetherHitIntervalMs", i(c.tether_hit_interval_ms)),
                ("tetherWidth", i(c.tether_width)),
            ]
        }),
        Action::HunterNetAttack(a) => g.rec("HunterNetAttack$Columns", |g| {
            let c = &a.columns;
            vec![
                ("cooldownMs", i(c.cooldown_ms)),
                ("forbidIfAttackWithinMs", i(c.forbid_if_attack_within_ms)),
                ("forbidIfAttackedInMs", i(c.forbid_if_attacked_in_ms)),
                ("initialCooldownMs", i(c.initial_cooldown_ms)),
                ("onCooldownReady", g.act(c.on_cooldown_ready)),
                ("onShot", g.act(c.on_shot)),
                ("projectile", s(&c.projectile)),
                ("projectileStartExtraRadius", i(c.projectile_start_extra_radius)),
                ("projectileStartZ", i(c.projectile_start_z)),
                ("range", i(c.range)),
                ("targetFilter", s(FILTER)),
                ("trapCastTimeMs", i(c.trap_cast_time_ms)),
            ]
        }),
        Action::LaserBall(a) => g.rec("LaserBall$Columns", |g| {
            let c = &a.columns;
            vec![
                ("detectionRadius", i(c.detection_radius)),
                ("firstHitDelayMs", i(c.first_hit_delay_ms)),
                ("hitFilter", s(FILTER)),
                ("hitFrequencyMs", i(c.hit_frequency_ms)),
                ("maxUnitPerActionList", ints(&c.max_unit_per_action_list)),
                ("onDetectedUnitActionList", g.acts(&c.on_detected_unit_action_list)),
            ]
        }),
        Action::LumberjackGhostWait(a) => g.rec("LumberjackGhostWait$Columns", |g| {
            let c = &a.columns;
            vec![
                ("actionToExecute", g.act(c.action_to_execute)),
                ("buffOverride", os(c.buff_override.as_deref())),
                ("buffToConsider", os(c.buff_to_consider.as_deref())),
                ("delayMs", i(c.delay_ms)),
                ("onAboutToDie", g.act(c.on_about_to_die)),
                ("portalTimerMs", i(c.portal_timer_ms)),
            ]
        }),
        Action::MusketeerSnipe(a) => g.rec("MusketeerSnipe$Columns", |g| {
            let c = &a.columns;
            vec![
                ("actionOnOutOfAmmo", g.act(c.action_on_out_of_ammo)),
                ("actionOnSnipe", g.act(c.action_on_snipe)),
                ("ammoCount", i(c.ammo_count)),
                ("ignorePendingDamageTargets", b(c.ignore_pending_damage_targets)),
                ("lockedTargetSnipeSideClip", i(c.locked_target_snipe_side_clip)),
                ("snipeMaxRange", i(c.snipe_max_range)),
                ("snipeMinRange", i(c.snipe_min_range)),
                ("snipeSideClip", i(c.snipe_side_clip)),
                ("snipeTargetFilter", s(FILTER)),
            ]
        }),
        Action::RollingProjectile(a) => g.rec("RollingProjectile$Columns", |_| {
            let c = &a.columns;
            vec![
                ("buffOnHit", s(&c.buff_on_hit)),
                ("buffTimeMs", i(c.buff_time_ms)),
                ("distanceX", i(c.distance_x)),
                ("distanceY", i(c.distance_y)),
                ("radius", i(c.radius)),
                ("speed", i(c.speed)),
                ("targetFilter", s(FILTER)),
            ]
        }),
        Action::ShapeSelector(a) => g.rec("ShapeSelector$Columns", |_| {
            let c = &a.columns;
            vec![
                ("actionOnSelf", os(c.action_on_self.as_deref())),
                ("actionOnSelfLeft", os(c.action_on_self_left.as_deref())),
                ("actionOnSelfRight", os(c.action_on_self_right.as_deref())),
                ("actions", strs(&c.actions)),
                ("checkOrigin", b(c.check_origin)),
                ("delaysMs", ints(&c.delays_ms)),
                ("onFinishedAction", os(c.on_finished_action.as_deref())),
                ("oncePerTarget", b(c.once_per_target)),
                ("parentAsInstigatorForSelfActions", b(c.parent_as_instigator_for_self_actions)),
                ("pauseTags", l(c.pause_tags)),
                ("shapeRadius", i(c.shape_radius)),
                ("targetFilter", s(FILTER)),
                ("targetSelectionMode", i(c.target_selection_mode)),
                ("waitForTarget", b(c.wait_for_target)),
            ]
        }),
        Action::SpawnGuard(a) => g.rec("SpawnGuard$Columns", |_| {
            let c = &a.columns;
            vec![
                ("appearBehindAtDistance", i(c.appear_behind_at_distance)),
                ("guardTags", l(c.guard_tags)),
                ("shadowTag", l(c.shadow_tag)),
                ("spawnAeo", os(c.spawn_aeo.as_deref())),
                ("spawnData", s(&c.spawn_data)),
                ("targetRadius", i(c.target_radius)),
            ]
        }),
        Action::TargetIndicatorAttack(a) => g.rec("TargetIndicatorAttack$Columns", |g| {
            let c = &a.columns;
            vec![
                ("attackCooldownMs", i(c.attack_cooldown_ms)),
                ("attackDelayMs", i(c.attack_delay_ms)),
                ("loadTimeMs", i(c.load_time_ms)),
                ("lookOffset", i(c.look_offset)),
                ("minimumRange", i(c.minimum_range)),
                ("onProjectileShootAction", g.act(c.on_projectile_shoot_action)),
                ("projectile", s(&c.projectile)),
                ("projectileStartZ", i(c.projectile_start_z)),
                ("range", i(c.range)),
                ("stopTags", l(c.stop_tags)),
                ("targetAoE", s(&c.target_aoe)),
                ("targetFilter", s(FILTER)),
                ("targetStartIndicationAction", g.act(c.target_start_indication_action)),
            ]
        }),
        Action::WarpCharacter(a) => return warp_character(g, a),
        _ => return Vec::new(),
    };
    vec![("columns", columns)]
}

fn warp_character(g: G, a: &crate::battle::action::warp_character::WarpCharacter) -> Vec<(&'static str, EventValue)> {
    let c = &a.columns;
    let columns = g.rec("WarpCharacter$Columns", |_| {
        vec![
            ("avoidBlocked", b(c.avoid_blocked)),
            ("avoidWater", b(c.avoid_water)),
            ("resetPath", b(c.reset_path)),
            ("resetPendingDamage", b(c.reset_pending_damage)),
            ("resetTarget", b(c.reset_target)),
            ("warpX", i(c.warp_x)),
            ("warpY", i(c.warp_y)),
        ]
    });
    let flight = a.flight.as_ref().map_or(EventValue::Null, |f| {
        g.rec("WarpCharacter$Flight", |_| {
            vec![
                ("acceleration", i(f.acceleration)),
                ("forceKeepTarget", b(f.force_keep_target)),
                ("offsetX", i(f.offset_x)),
                ("offsetY", i(f.offset_y)),
                ("onWarpEnd", os(f.on_warp_end.as_deref())),
                ("speedPerStep", i(f.speed_per_step)),
            ]
        })
    });
    vec![("columns", columns), ("flight", flight)]
}
