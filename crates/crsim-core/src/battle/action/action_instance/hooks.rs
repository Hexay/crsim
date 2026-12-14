//! The overridable hooks, dispatched over `Run`: the run is taken out by serial, its hook
//! called, and put back. A run with no override answers with the default. Generated.
#![allow(unused_variables, clippy::single_match)]

use super::{finish_base, put_run, take_run};
use crate::battle::action::action_run::Run;
use crate::battle::action::damage_heard::DamageHeard;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

pub fn update(w: &mut BattleWorld, holder: EntityRef, serial: u32) {
    let Some(mut run) = take_run(w, holder, serial) else {
        return;
    };
    match &mut run {
        Run::AirToGroundRun(r) => r.update(w, holder, serial),
        Run::AliveTimerRun(r) => r.update(w, holder, serial),
        Run::ArcPullRun(r) => r.update(w, holder, serial),
        Run::AttackChainRun(r) => r.update(w, holder, serial),
        Run::BarbReRollRun(r) => r.update(w, holder, serial),
        Run::BerserkRun(r) => r.update(w, holder, serial),
        Run::BlowdartControllerRun(r) => r.update(w, holder, serial),
        Run::BlowdartControllerRunCopy(r) => r.update(w, holder, serial),
        Run::BlowdartDamageRun(r) => r.update(w, holder, serial),
        Run::BlowdartDartSelectRun(r) => r.update(w, holder, serial),
        Run::BossBanditAbilityRun(r) => r.update(w, holder, serial),
        Run::BurstAttackRun(r) => r.update(w, holder, serial),
        Run::CannonBarrageRun(r) => r.update(w, holder, serial),
        Run::CaptureRun(r) => r.update(w, holder, serial),
        Run::CardDeployListenerRun(r) => r.update(w, holder, serial),
        Run::ChainProjectileAttackRun(r) => r.update(w, holder, serial),
        Run::ChampionController(r) => r.update(w, holder, serial),
        Run::ChefCookingRun(r) => r.update(w, holder, serial),
        Run::CloneMove(r) => r.update(w, holder, serial),
        Run::CollectFriendsRun(r) => r.update(w, holder, serial),
        Run::CounterRun(r) => r.update(w, holder, serial),
        Run::DamagingPushBackRun(r) => r.update(w, holder, serial),
        Run::DashingAttackChainRun(r) => r.update(w, holder, serial),
        Run::ExecutionerRun(r) => r.update(w, holder, serial),
        Run::FlipFlopRun(r) => r.update(w, holder, serial),
        Run::GhostEvoRun(r) => r.update(w, holder, serial),
        Run::GiantBufferBuffRun(r) => r.update(w, holder, serial),
        Run::GoblinDrillRelocateRun(r) => r.update(w, holder, serial),
        Run::GoblinHutLifeStateRun(r) => r.update(w, holder, serial),
        Run::GoblinsteinRun(r) => r.update(w, holder, serial),
        Run::GroundToAirRun(r) => r.update(w, holder, serial),
        Run::GuardRun(r) => r.update(w, holder, serial),
        Run::HideRun(r) => r.update(w, holder, serial),
        Run::HunterNetAttackRun(r) => r.update(w, holder, serial),
        Run::InertActionRun(r) => r.update(w, holder, serial),
        Run::IntervalRun(r) => r.update(w, holder, serial),
        Run::KnockbackRun(r) => r.update(w, holder, serial),
        Run::LaserBallRun(r) => r.update(w, holder, serial),
        Run::RampingBeamRun(r) => r.update(w, holder, serial),
        Run::LumberjackGhostWaitRun(r) => r.update(w, holder, serial),
        Run::MegaMinionHeroAbilityRun(r) => r.update(w, holder, serial),
        Run::MusketeerSnipeRun(r) => r.update(w, holder, serial),
        Run::OverrideAbilityButtonStateRun(r) => r.update(w, holder, serial),
        Run::PlayAnimationIfHasTargetRun(r) => r.update(w, holder, serial),
        Run::PopBalloonsRun(r) => r.update(w, holder, serial),
        Run::PushbackFromInstigatorRun(r) => r.update(w, holder, serial),
        Run::ResetableAreaEffectRun(r) => r.update(w, holder, serial),
        Run::RollingRun(r) => r.update(w, holder, serial),
        Run::RunActionAtHealthRun(r) => r.update(w, holder, serial),
        Run::RunActionOnInstigatorDeathRun(r) => r.update(w, holder, serial),
        Run::RunActionOnTroopDestroyedRun(r) => r.update(w, holder, serial),
        Run::SetIndicatorOnTargetRun(r) => r.update(w, holder, serial),
        Run::ShapeSelectorRun(r) => r.update(w, holder, serial),
        Run::SoulDrainRun(r) => r.update(w, holder, serial),
        Run::SpawnGuardFirstRun(r) => r.update(w, holder, serial),
        Run::SummonRun(r) => r.update(w, holder, serial),
        Run::TargetIndicatorAttackRun(r) => r.update(w, holder, serial),
        Run::TauntRun(r) => r.update(w, holder, serial),
        Run::TimerQuestRun(r) => r.update(w, holder, serial),
        Run::UppercutRun(r) => r.update(w, holder, serial),
        Run::WaitToActivateRun(r) => r.update(w, holder, serial),
        Run::WarpRun(r) => r.update(w, holder, serial),
        Run::WithDurationRun(r) => r.update(w, holder, serial),
        #[cfg(test)]
        Run::Probe(r) => r.update(w, holder, serial),
        _ => {}
    }
    put_run(w, holder, serial, run);
}

pub fn start_listed(w: &mut BattleWorld, holder: EntityRef, serial: u32) {
    let Some(mut run) = take_run(w, holder, serial) else {
        return;
    };
    match &mut run {
        Run::AttackChainRun(r) => r.start_listed(w, holder, serial),
        _ => {}
    }
    put_run(w, holder, serial, run);
}

pub fn retrigger(
    w: &mut BattleWorld,
    holder: EntityRef,
    serial: u32,
    instigator: Option<EntityRef>,
) {
    let Some(mut run) = take_run(w, holder, serial) else {
        return;
    };
    match &mut run {
        Run::AirToGroundRun(r) => r.retrigger(w, holder, serial, instigator),
        Run::BlowdartControllerRun(r) => r.retrigger(w, holder, serial, instigator),
        Run::BlowdartDamageRun(r) => r.retrigger(w, holder, serial, instigator),
        Run::MegaMinionHeroAbilityRun(r) => r.retrigger(w, holder, serial, instigator),
        Run::PopBalloonsRun(r) => r.retrigger(w, holder, serial, instigator),
        Run::ResetableAreaEffectRun(r) => r.retrigger(w, holder, serial, instigator),
        Run::TauntRun(r) => r.retrigger(w, holder, serial, instigator),
        Run::WithDurationRun(r) => r.retrigger(w, holder, serial, instigator),
        #[cfg(test)]
        Run::Probe(r) => r.retrigger(w, holder, serial, instigator),
        _ => {}
    }
    put_run(w, holder, serial, run);
}

pub fn same_run(
    w: &mut BattleWorld,
    holder: EntityRef,
    serial: u32,
    instigator: Option<EntityRef>,
) -> bool {
    let Some(mut run) = take_run(w, holder, serial) else {
        return true;
    };
    let out = match &mut run {
        Run::BlowdartControllerRun(r) => r.same_run(&*w, holder, serial, instigator),
        Run::BlowdartDamageRun(r) => r.same_run(&*w, holder, serial, instigator),
        _ => true,
    };
    put_run(w, holder, serial, run);
    out
}

pub fn object_left(w: &mut BattleWorld, holder: EntityRef, serial: u32, left_id: i32) {
    let Some(mut run) = take_run(w, holder, serial) else {
        return;
    };
    match &mut run {
        Run::BarbReRollRun(r) => r.object_left(w, holder, serial, left_id),
        Run::BlowdartControllerRun(r) => r.object_left(w, holder, serial, left_id),
        Run::ChefCookingRun(r) => r.object_left(w, holder, serial, left_id),
        Run::GhostEvoRun(r) => r.object_left(w, holder, serial, left_id),
        Run::GoblinHutLifeStateRun(r) => r.object_left(w, holder, serial, left_id),
        Run::GoblinsteinRun(r) => r.object_left(w, holder, serial, left_id),
        Run::GuardRun(r) => r.object_left(w, holder, serial, left_id),
        Run::HideRun(r) => r.object_left(w, holder, serial, left_id),
        Run::HunterNetAttackRun(r) => r.object_left(w, holder, serial, left_id),
        Run::MegaMinionHeroAbilityRun(r) => r.object_left(w, holder, serial, left_id),
        Run::MusketeerSnipeRun(r) => r.object_left(w, holder, serial, left_id),
        Run::PushbackFromInstigatorRun(r) => r.object_left(w, holder, serial, left_id),
        Run::ResetableAreaEffectRun(r) => r.object_left(w, holder, serial, left_id),
        Run::SetIndicatorOnTargetRun(r) => r.object_left(w, holder, serial, left_id),
        Run::SummonRun(r) => r.object_left(w, holder, serial, left_id),
        Run::TauntRun(r) => r.object_left(w, holder, serial, left_id),
        Run::UppercutRun(r) => r.object_left(w, holder, serial, left_id),
        Run::WarpRun(r) => r.object_left(w, holder, serial, left_id),
        _ => {}
    }
    put_run(w, holder, serial, run);
}

pub fn reference_stored(w: &mut BattleWorld, holder: EntityRef, serial: u32, reference_id: i32) {
    let Some(mut run) = take_run(w, holder, serial) else {
        return;
    };
    match &mut run {
        Run::MusketeerSnipeRun(r) => r.reference_stored(w, holder, serial, reference_id),
        _ => {}
    }
    put_run(w, holder, serial, run);
}

pub fn child_spawned(w: &mut BattleWorld, holder: EntityRef, serial: u32, child_id: i32) {
    let Some(mut run) = take_run(w, holder, serial) else {
        return;
    };
    match &mut run {
        Run::RunActionOnTroopDestroyedRun(r) => r.child_spawned(w, holder, serial, child_id),
        _ => {}
    }
    put_run(w, holder, serial, run);
}

pub fn owner_leaving(w: &mut BattleWorld, holder: EntityRef, serial: u32) {
    let Some(mut run) = take_run(w, holder, serial) else {
        return;
    };
    match &mut run {
        Run::GoblinsteinRun(r) => r.owner_leaving(w, holder, serial),
        _ => {}
    }
    put_run(w, holder, serial, run);
}

pub fn attack_ended(w: &mut BattleWorld, holder: EntityRef, serial: u32) {
    let Some(mut run) = take_run(w, holder, serial) else {
        return;
    };
    match &mut run {
        Run::BerserkRun(r) => r.attack_ended(w, holder, serial),
        Run::BurstAttackRun(r) => r.attack_ended(w, holder, serial),
        Run::GhostEvoRun(r) => r.attack_ended(w, holder, serial),
        Run::GiantBufferBuffRun(r) => r.attack_ended(w, holder, serial),
        Run::MusketeerSnipeRun(r) => r.attack_ended(w, holder, serial),
        _ => {}
    }
    put_run(w, holder, serial, run);
}

pub fn offered_buff(w: &mut BattleWorld, holder: EntityRef, serial: u32, buff: String) -> String {
    let Some(mut run) = take_run(w, holder, serial) else {
        return buff;
    };
    let out = match &mut run {
        Run::LumberjackGhostWaitRun(r) => r.offered_buff(w, holder, serial, buff),
        _ => buff,
    };
    put_run(w, holder, serial, run);
    out
}

pub fn damage_heard(w: &mut BattleWorld, holder: EntityRef, serial: u32, hit: &mut DamageHeard) {
    let Some(mut run) = take_run(w, holder, serial) else {
        return;
    };
    match &mut run {
        Run::CounterRun(r) => r.damage_heard(w, holder, serial, hit),
        _ => {}
    }
    put_run(w, holder, serial, run);
}

pub fn ability_paid(w: &mut BattleWorld, holder: EntityRef, serial: u32, unit: EntityRef) {
    let Some(mut run) = take_run(w, holder, serial) else {
        return;
    };
    match &mut run {
        Run::ChampionController(r) => r.ability_paid(w, holder, serial, unit),
        _ => {}
    }
    put_run(w, holder, serial, run);
}

/// Which AttackChainRun and ShapeSelector.Run override; from
/// inside a run's own hook (its run taken out) it answers as the base.
pub fn finish(w: &mut BattleWorld, holder: EntityRef, serial: u32) {
    let Some(mut run) = take_run(w, holder, serial) else {
        return;
    };
    match &mut run {
        Run::AttackChainRun(r) => r.finish(w, holder, serial),
        Run::ShapeSelectorRun(r) => r.finish(w, holder, serial),
        _ => finish_base(w, holder, serial),
    }
    put_run(w, holder, serial, run);
}

pub fn stop(w: &mut BattleWorld, holder: EntityRef, serial: u32) {
    let Some(mut run) = take_run(w, holder, serial) else {
        return;
    };
    match &mut run {
        Run::PushbackFromInstigatorRun(r) => r.stop(w, holder, serial),
        Run::ResetableAreaEffectRun(r) => r.stop(w, holder, serial),
        Run::RunActionOnTroopDestroyedRun(r) => r.stop(w, holder, serial),
        Run::ShapeSelectorRun(r) => r.stop(w, holder, serial),
        Run::TargetIndicatorAttackRun(r) => r.stop(w, holder, serial),
        _ => {}
    }
    put_run(w, holder, serial, run);
}
