//! The component objects the state line renders two levels deep:
//! GridEntity, HitPoints, TargetingState, SelectionChain (TargetingOutcome one level down),
//! MovementState (Route one level down), StateTimers and BuffInstance.

use serde_json::Value;

use crsim_core::battle::unit::battle_world::BattleWorld;
use crsim_core::battle::unit::buff_instance::BuffInstance;
use crsim_core::pathfinding::combat::hit_points::HitPoints;
use crsim_core::pathfinding::grid_entity::GridEntity;
use crsim_core::pathfinding::r#move::movement_state::MovementState;
use crsim_core::pathfinding::state::state_timers::StateTimers;
use crsim_core::pathfinding::target::selection_chain::SelectionChain;
use crsim_core::pathfinding::target::targeting_state::TargetingState;

use super::{obj, opt_ref, r, refs};

/// GridEntity's fields (flag bits and the beside-building query excluded) and its z total.
pub fn grid_entity(g: &GridEntity) -> Value {
    obj! {
        "air" => g.air,
        "alive" => g.alive,
        "attached" => g.attached,
        "blockCountdownMs" => g.block_countdown_ms,
        "building" => g.building,
        "clone" => g.clone,
        "collisionRadius" => g.collision_radius,
        "crownTower" => g.crown_tower,
        "delay" => g.delay,
        "deployCountdown" => g.deploy_countdown,
        "dirX" => g.dir_x,
        "dirY" => g.dir_y,
        "flags" => g.flags,
        "heightOffset" => g.height_offset,
        "id" => g.id,
        "kingCandidate" => g.king_candidate,
        "lane" => g.lane,
        "mass" => g.mass,
        "movedSinceCopy" => g.moved_since_copy,
        "movementActive" => g.movement_active,
        "movementComponent" => g.movement_component,
        "name" => g.name.as_str(),
        "occluder" => g.occluder,
        "occludes" => g.occludes,
        "pendingDamageAmount" => g.pending_damage_amount,
        "pendingDamageDurationMs" => g.pending_damage_duration_ms,
        "pendingFlags" => g.pending_flags,
        "prevX" => g.prev_x,
        "prevY" => g.prev_y,
        "prevZ" => g.prev_z,
        "side" => g.side,
        "squaredDistanceReduction" => g.squared_distance_reduction,
        "state" => g.state,
        "targetable" => g.targetable,
        "type" => g.entity_type,
        "x" => g.x,
        "y" => g.y,
        "z" => g.z,
        "zTotal" => g.z.wrapping_add(g.height_offset),
    }
}

pub fn hit_points(h: &HitPoints) -> Value {
    obj! {
        "decayCarry" => h.decay_carry,
        "decayStep" => h.decay_step,
        "hitPoints" => h.hit_points,
        "lastHitHeading" => h.last_hit_heading,
        "maximum" => h.maximum,
        "shield" => h.shield,
        "shieldMaximum" => h.shield_maximum,
    }
}

/// TargetingState's fields (config, globals and reference listener excluded).
pub fn targeting(w: &BattleWorld, t: &TargetingState) -> Value {
    obj! {
        "aliveCheckBypass" => t.alive_check_bypass,
        "attackBlockTimerMs" => t.attack_block_timer_ms,
        "attackResumeFlag" => t.attack_resume_flag,
        "attackSequenceIndex" => t.attack_sequence_index,
        "attackStartDelayMs" => t.attack_start_delay_ms,
        "attackTimeRoundedUp" => t.attack_time_rounded_up,
        "attackTimerMs" => t.attack_timer_ms,
        "burstDelayTimerMs" => t.burst_delay_timer_ms,
        "burstOriginX" => t.burst_origin_x,
        "burstOriginY" => t.burst_origin_y,
        "burstProgressMs" => t.burst_progress_ms,
        "chargeStrike" => t.charge_strike,
        "dashChainCount" => t.dash_chain_count,
        "dashFirstX" => t.dash_first_x,
        "dashFirstY" => t.dash_first_y,
        "dashWindupMs" => t.dash_windup_ms,
        "hitBookkeepingCount" => t.hit_bookkeeping_count,
        "hitBookkeepingFlag" => t.hit_bookkeeping_flag,
        "hitInProgress" => t.hit_in_progress,
        "hitInProgressWithoutReference" => t.hit_in_progress_without_reference,
        "hitStarted" => t.hit_started,
        "hitTargetIds" => t.hit_target_ids.clone(),
        "instantHit" => t.instant_hit,
        "keptByPendingDamageCheck" => t.kept_by_pending_damage_check,
        "lastReferenceX" => t.last_reference_x,
        "lastReferenceY" => t.last_reference_y,
        "lastReferenceZ" => t.last_reference_z,
        "loadTimerMs" => t.load_timer_ms,
        "movementComponentActive" => t.movement_component_active,
        "owner" => r(w, t.owner),
        "previousReference" => opt_ref(w, t.previous_reference),
        "reference" => opt_ref(w, t.reference),
        "rememberedTargetIds" => t.remembered_target_ids.clone(),
        "resumeDelayElapsedMs" => t.resume_delay_elapsed_ms,
        "resumeDelayMs" => t.resume_delay_ms,
        "retargetCooldownMs" => t.retarget_cooldown_ms,
        "routeLeadsAway" => t.route_leads_away,
        "skipSelectionNextVisit" => t.skip_selection_next_visit,
        "specialChargeTimerMs" => t.special_charge_timer_ms,
        "specialLoadPending" => t.special_load_pending,
        "specialLoadTimerMs" => t.special_load_timer_ms,
        "targetLockingBuffs" => t.target_locking_buffs,
        "targetLostTimerMs" => t.target_lost_timer_ms,
        "targetingComponentActive" => t.targeting_component_active,
        "visitHoldMs" => t.visit_hold_ms,
        "visitSuspended" => t.visit_suspended,
    }
}

/// SelectionChain's getOutcome/getRegisteredTowers/getSeed; the outcome's Runnable is `<fn>`.
pub fn selection(w: &BattleWorld, s: &SelectionChain) -> Value {
    let o = &s.outcome;
    let outcome = obj! {
        "resumeRequested" => o.resume_requested,
        "routePreparationRequested" => o.route_preparation_requested,
        "routePreparer" => if o.route_preparer { Value::from("<fn>") } else { Value::Null },
    };
    obj! {
        "outcome" => outcome,
        "registeredTowers" => refs(w, &s.registered_towers),
        "seed" => opt_ref(w, s.seed),
    }
}

pub fn movement(m: &MovementState) -> Value {
    obj! {
        "attackPushback" => m.attack_pushback,
        "avoidanceBlend" => m.avoidance_blend,
        "blockCountdown" => m.block_countdown,
        "chargeProgress" => m.charge_progress,
        "dashStopsInRange" => m.dash_stops_in_range,
        "dashTimeMs" => m.dash_time_ms,
        "explicitX" => m.explicit_x,
        "explicitY" => m.explicit_y,
        "jumpAbsoluteHeights" => m.jump_absolute_heights.clone(),
        "jumpHeights" => m.jump_heights.clone(),
        "jumpTotalDistance" => m.jump_total_distance,
        "moveTimeMs" => m.move_time_ms,
        "moveTimeMsCopy" => m.move_time_ms_copy,
        "pushCount" => m.push_count,
        "pushStuck" => m.push_stuck,
        "pushUnclamped" => m.push_unclamped,
        "pushX" => m.push_x,
        "pushY" => m.push_y,
        "pushbackBudget" => m.pushback_budget,
        "pushbackInFlight" => m.pushback_in_flight,
        "route" => obj! { "empty" => m.route.is_empty() },
        "routeDirX" => m.route_dir_x,
        "routeDirY" => m.route_dir_y,
        "routeLeadsAway" => m.route_leads_away,
        "targetX" => m.target_x,
        "targetY" => m.target_y,
        "waypointReached" => m.waypoint_reached,
        "workVector" => m.work_vector.to_vec(),
    }
}

pub fn timers(w: &BattleWorld, t: &StateTimers) -> Value {
    obj! {
        "abilityCountdown" => t.ability_countdown,
        "abilityReady" => t.ability_ready,
        "abilityWarningCountdown" => t.ability_warning_countdown,
        "attached" => t.attached,
        "dashImmunityRemainingMs" => t.dash_immunity_remaining_ms,
        "followTarget" => opt_ref(w, t.follow_target),
        "hideCounterMs" => t.hide_counter_ms,
        "morphCountdownMs" => t.morph_countdown_ms,
        "removalRequested" => t.removal_requested,
        "spawnImmune" => t.spawn_immune,
        "spawnImmuneElapsedMs" => t.spawn_immune_elapsed_ms,
        "stopsAtGoalRow" => t.stops_at_goal_row,
    }
}

/// The buff instance's fields (its row excluded) plus `buff`: the row's name.
pub fn buff_instance(w: &BattleWorld, b: &BuffInstance) -> Value {
    obj! {
        "buff" => b.buff.name.as_str(),
        "castId" => b.cast_id,
        "hitCounter" => b.hit_counter,
        "key" => b.key.as_str(),
        "packedLevel" => b.packed_level,
        "parent" => opt_ref(w, b.parent),
        "remaining" => b.remaining,
        "side" => b.side,
        "source" => opt_ref(w, b.source),
        "sourceLauncherId" => b.source_launcher_id,
        "spawnTimer" => b.spawn_timer,
        "spawnWaveMade" => b.spawn_wave_made,
        "spawnsLeft" => b.spawns_left,
        "total" => b.total,
    }
}
