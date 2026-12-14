//! The second half of ActionRows.READS (see reads.rs).

pub fn reads(class_type: &str) -> Option<&'static [&'static str]> {
    Some(match class_type {
        "ActionAirToGround" => &[
            "OnlyAffectFlyers", "TransitionDuration", "TotalDuration", "ResetPathAtEnd",
            "ResetPathAtLanding", "AllowIsGroundTagOnIdle", "CloneTriggersLandingActions",
            "ActionOnLanding", "ActionOnLandingEnd", "ActionOnGround",
        ],
        "ActionGroundToAir" => &[
            "FlyingHeight", "TransitionDuration", "TotalDuration", "ResetPathInAir",
            "ResetPathWhenBackToGround", "GameTagsToSetOnToAirState", "GameTagsToSetOnOnAirState",
            "GameTagsToSetOnToGroundState", "ActionOnFlyHeightReached", "ActionOnStartDescending",
            "ActionOnGround",
        ],
        "ActionMegaKnightUppercut" => &[
            "PushBackStrength", "PushRadiusDirectionalOffset", "ResetPushbackIfStronger",
            "DistanceProportinalPush", "IgnorePushbackChecks", "OnlyRunActionOnPushback",
            "DoFollowUpJump", "DashFollowUpMinRange", "DashFollowUpMaxRange", "DashFollowUpDelay",
            "DashFollowUpUseRadius", "DashFollowUpTrackEffect", "DashFollowUpStartEffect",
            "ResetAvoidanceAtPushback", "LockTargetAfterUppercut", "ActionOnTargets",
        ],
        "ActionDamagingPushBack" => &[
            "PushBackStrength", "PushBackRadius", "ContinuosPushBack", "DistanceProportinalPush",
            "PushBackDamage", "AffectInvisible", "AffectFlying", "AffectBuildings",
            "FullPushBackCollisionCheck", "PushToSide", "PushRadiusDirectionalOffset",
            "OnPushEffect", "OnPushEffectMinInterval", "GameObjectFilter", "PushFilter",
        ],
        "ActionKnockback" => &[
            "Height", "Duration", "ApplyNoCollisionTag", "PassInstigatorToLandingAction",
            "ActionOnLanding", "LandingEffect", "AttachedEffect",
        ],
        "ActionSpawnResetableAeO" => &[
            "Aeo", "OffsetX", "OffsetY", "StopAeoIfParentHasCombatDisabled",
            "StayAliveAfterParentDiesDuration",
        ],
        "ActionFilterByEnemy" => &[
            "IsEnemyAction", "IsSameTeamAction",
        ],
        "ActionAeoRunActionAtAliveTimer" => &[
            "AliveTimeList", "Actions", "AllowRepeatAction",
        ],
        "ActionLaserBall" => &[
            "DetectionRadius", "FirstHitDelay", "HitFrequency", "PermanentDetection",
            "ResetDetetcedUnitsAfterHit", "DetectionCooldownAfterHit", "HitFilter",
            "MaxUnitPerActionList", "OnDetectedUnitActionList", "OnAttackActionList",
            "TargetEffectList", "MainEffectList",
        ],
        "ActionRampingBeamAttack" => &[
            "MaxBeams", "Range", "MinimumRange", "LoadTime", "HitSpeed", "StageDurations",
            "DamageStages", "TargetFilter", "ResetOnShieldLost", "Singleton", "SourceOffsetY",
            "BeamEffects",
        ],
        "ActionSpawnGuard" => &[
            "SpawnData", "AppearBehindAtDistance", "TargetRadius", "PushBackStrength",
            "PushBackRadius", "ContinuosPushBack", "DistanceProportinalPush", "PushBackDamage",
            "HitFilter", "SpawnAEO",
        ],
        "ActionBossBanditAbility" => &[
            "WarpDelay", "LockDelay", "ReleaseLockDelay", "WarpAction", "WaitForDashToFinish",
            "AllowWarpWhenMovementSpeedZero", "AllowWarpWhenAttackSpeedZero",
        ],
        "ActionWarpCharacter" => &[
            "WarpMode", "WarpX", "WarpY", "ResetPath", "ResetTarget", "AvoidWaterVertically",
            "AvoidBlockedTilesVertically", "ResetPendingDamageAtWarp", "WarpPositionEffect",
            "WarpTargetEffect", "Speed", "Acceleration", "OffsetX", "OffsetY",
            "OffsetToTargetConsideringDirectionToTower", "ForceKeepTargetAfterWarp",
            "MakeUntargetableForTickAfterWarp", "OnWarpEndAction", "TargetResolver",
            "XWarpExpression", "YWarpExpression",
        ],
        "ActionSetIndicatorOnTarget" => &[
            "TargetResolver", "OnPickNewTargetAction", "OnTargetDiedAction",
            "GameTagsToSetWhileHasNotTarget", "GameTagsToSetWhileHasTarget", "PauseIfInCooldown",
            "DelayBeforeSearchForNextTarget", "PlayerTargetterEffect", "EnemyTargetterEffect",
            "RadiusListForEffectSelection", "PlayerTargettedEffectList",
            "EnemyTargettedEffectList", "PlayerCircleTargetIndicatorList",
            "EnemyCircleTargetIndicatorList", "PinnedActiveExpression",
            "PinnedPositionXExpression", "PinnedPositionYExpression",
        ],
        "ActionMegaMinionHeroAbility" => &[
            "ActionToGetTargetFrom", "ActionToExecute", "HasTargetOnDeployAction",
            "NoTargetOnDeployAction", "ReturnToOrigin", "ReturnOnTargetDeath", "ReturnDelay",
            "ReturnWarpAction", "WarpWindowActiveKey", "WarpWindowOriginXKey",
            "WarpWindowOriginYKey", "SpellTargetIndicatorFilename", "SpellTargetIndicatorClipName",
        ],
        "ActionTargetIndicatorAttack" => &[
            "LoadTime", "TargetIndicatorDelay", "AttackDelay", "AttackCooldown", "Range",
            "MinimumRange", "TargetFilter", "TargetAoE", "Projectile", "ProjectileStartZ",
            "ProjectileOffsetToCharacterLookDirection", "GameTagsToSetToStopTargetIndication",
            "TargetStartIndicationAction", "OnProjectileShootAction",
        ],
        "ActionRunIfGameObjectExists" => &[
            "GameObjectFilter", "MatchName", "ExcludeName", "NumMatchesNeeded", "ActionToRun",
            "ActionToRunIfNoMatch",
        ],
        "ActionRunIfInstigatorMatches" => &[
            "GameObjectFilter", "MatchName", "ActionToRun", "ActionToRunIfNoMatch",
        ],
        "ActionSetCharacterLevel" => &[
            "RelativeLevelAdjustment", "AbsoluteLevelToSet", "RelativeLevelAdjustmentExpression",
            "ExecuteOnParent",
        ],
        "ActionDealDamage" => &[
            "BaseDamageAmount", "BaseDamageType",
        ],
        "ActionCounter" => &[
            "Duration", "Cooldown", "TriggerCount", "DamageKey", "SelfAction", "InstigatorAction",
            "IncludedFilter", "DefenseScalar", "AttackerRangeThreshold", "CounterProjectiles",
            "CounterFlying", "DeployActive",
        ],
        "ActionTakeDamage" => &[
            "Damage", "AddedDamage",
        ],
        "ActionDamageReaction" => &["Duration", "SelfAction", "InstigatorAction"],
        "ActionGiantBufferCollectFriends" => &[
            "Cooldown", "MaxFriendlyTroops", "TargetFilter", "DistanceToGetTargets",
            "DistanceToBuff", "DistanceToUnbuff", "UseAbility", "BuffDelay", "OnBuffAction",
            "OnTargetBuffAction", "Projectile", "ActionWhenUnitBuffed",
        ],
        "ActionGiantBufferBuff" => &[
            "AttackAmount", "AttackAmountAction", "OnFinishedAction", "AddedDamage",
            "AddedCrownTowerDamage", "FinishIfInstigatorDies", "InstigatorDepth", "RefreshTime",
            "DamageMultiplierPerUnitNames", "DamageMultiplierPerUnitValues",
            "VisualActionForEnemyTarget",
        ],
        "ActionGhostEvoAction" => &[
            "SummonDistance", "DamageAEO", "DamageAEOSpawnDelay", "SummonSpawnDelay",
            "LeftSummonAreaType", "RightSummonAreaType", "SummonActionData",
        ],
        "ActionGhostEvoSpawnSummon" => &[
            "LeftSummonType", "RightSummonType", "InstantHitForSummons", "ActionOnSummons",
            "UseDeployForSummons",
        ],
        // AttachToProjectileTarget (17.456, BalloonHero's target marker) only places the effect.
        "ActionPlayEffect" => &[
            "Effect", "EffectFlags", "OverrideDuration", "OverrideScale", "SpriteName",
            "SpriteVisibility", "PrefabAsset", "OffsetZ", "TargetOffsetZ", "PauseIfTrue",
            "AttachToProjectileTarget",
        ],
        "ActionGoblinHutLifeState" => &[
            "SpawnInterval", "SpawnData", "SpawnNumber", "SpawnOffset", "SingleDeployOffsetAngle",
            "ObjectFilter", "OnSpawnAction", "OnStartSpawningAction", "OnStartWaitingAction",
            "ToggleEffectTag",
        ],
        "ActionSkeletonBarrelPopBalloon" => &[
            "TransitionTime", "DropBalloonAtHpList", "BalloonPopStartFrameList",
            "BalloonPopEndFrameList", "BalloonFlyStartFrameList", "BalloonFlyEndFrameList",
            "UseSpecialKamikaze", "SpecialKamikazeStartFrameList", "SpecialKamikazeEndFrameList",
            "SpecialDeployStartFrameLabel", "SpecialDeployEndFrameLabel", "ContainerAeoList",
            "OverrideKamikazeDoubleContainer", "TotalBalloons", "OffsetXList", "OffsetYList",
            "OnPopBalloonEffectList",
        ],
        "ActionPlayAnimationIfHasTarget" => &[
            "TargetStartFrame", "TargetEndFrame", "IdleStartFrame", "IdleEndFrame", "Priority",
        ],
        "ActionBerserk" => &[],
        "ActionBurstAttack" => &[
            "MaxChargeCount", "RechargeTime", "RechargeIncrement", "AttackSequenceIndices",
            "DepletedAttackSequenceIndex", "IndicatorFileName", "IndicatorExportName",
            "IndicatorOffsetYBlue", "IndicatorOffsetYRed", "AIStateName",
        ],
        "ActionMusketeerSnipe" => &[
            "AmmoCount", "LockedTargetSnipeSideClip", "SnipeMaxRange", "SnipeMinRange",
            "SnipeTargetFilter", "SnipeSideClip", "IgnorePendingDamageTargets", "ActionOnSnipe",
            "ActionOnOutOfAmmo", "TargetingEffects", "TargetingEffectVerticalOffset",
            "FinalCrosshairFadeTime", "LoopingEffectWhileHasBullets",
            "ExtraSpellTargetIndicatorFile", "ExtraSpellTargetIndicator",
            "ExtraSpellTargetIndicatorXOffset", "ExtraSpellTargetIndicatorYOffset",
        ],
        "ActionBlowdartGoblinEvoDartSelect" => &[
            "ActionToTakeDataFrom", "SpecialProjectile",
        ],
        "ActionBlowdartGoblinEvoController" => &[
            "Duration", "CrownTowerDuration", "StackAmountChecks", "MaxStacks", "SpawnInterval",
            "AeoList", "OnStackIncrementAction",
        ],
        "ActionBlowdartGoblinEvoDamage" => &[
            "ActionToGetDataFrom", "Duration", "HitSpeed", "CrownTowerDuration",
            "CrownDamageDamageMultiplier", "DamageList", "OnHitAction",
        ],
        "ActionChainProjectileAttack" => &[
            "Projectiles", "ChainRange", "ChainTargets", "MaxChainLength", "RepeatTargets",
            "DeprioritizeRepeatTargets", "MaximumTargetsToRememberForRepeatChecks", "MaxTime",
            "ChainDelays",
        ],
        "ActionHunterNetAttack" => &[
            "Cooldown", "InitialCooldown", "Range", "MinRange", "ProjectileStartZ",
            "ActionOnCooldownReady", "ActionOnPrepareShot", "ActionOnShot", "TargetFilter",
            "Projectile", "TrapCastTime", "ForbidNetShotIfAttackWithin",
            "ForbidNetShotIfAttackedIn", "ProjectileStartExtraRadius",
        ],
        "ActionRunForcedAnimationOnce" => &[
            "PlaybackDuration", "CustomStateNumber", "PointToInstigator", "ForcedDuration",
        ],
        "ActionStopForcedAnimation" => &[],
        "ActionAttackChain" => &[
            "TargetResolver", "ChainCount", "ResetTargetAfterReach", "PerformAttackOnReach",
            "ReachRange", "MaxDurationMs", "ChainCompleteIfTrue", "PauseIfAttackSpeedZero",
            "StopMovementWhenAtTarget", "ForgetTargetRange", "ForgetRangeAlwaysOn",
            "ForgetAllTargetsIfNoNewOnes", "ForgetOldestTargetIfNoNewOnes",
            "CanUseDefaultTargetAsFallback", "OnChainBegan", "OnReachTarget", "OnTargetDied",
            "OnChainComplete", "OnNoTargetFound", "OnFinishedAction", "ChainPhaseBuff",
        ],
        "ActionDashingAttackChain" => &[
            "TargetResolver", "DashCount", "ResetTargetAfterDash", "OnDashChainBegan",
            "OnDashReachTarget", "OnTargetDied", "OnChainComplete", "OnNoTargetFound",
        ],
        "ActionRunActionOnCallbackWithThreshold" => &[
            "ActionToRun", "TimeThreshold", "TriggerOnParentDamaged", "TriggerOnAttacked",
        ],
        "ActionSetAnimationModifier" => &[
            "Parameter", "Value",
        ],
        "ActionClone" => &[
            "OnClonedAction", "CloneDuration", "SpawnDeployBaseAnim", "CardDataForStats",
        ],
        "ActionMirroredExtraSpell" => &[
            "Projectile",
        ],
        "ActionCreateParallelProjectiles" => &[
            "ProjectileType", "ProjectileCount", "ProjectileDistance",
        ],
        "ActionSpawn" => &[
            "SpawnData", "SpawnType", "Count", "SpawnRadius", "DeployTime", "SpawnLevelIndex",
            "UseDeploy", "IsEnemy", "IsDeathSpawn", "IsSpawnConstPriority", "SpawnPushback",
            "IgnoreEffects", "UseMorph", "AddToSourceGroup", "SpawnAsClone",
            "InheritPrestigeFromParent", "ParentGOAsSource", "ShareContext",
            "ValidatePlacementAsBuilding", "ActionToRunOnSpawned", "AbsoluteX", "AbsoluteY",
            "RelativeX", "RelativeY", "MirroredX", "MirroredY", "XPositionExpression",
            "YPositionExpression", "OffsetX", "OffsetY", "SpawnTime", "InstigatorAsBuffController",
            "StartPositionZOffset", "TargetExprX", "TargetExprY", "TargetFromContextName",
            "UseScratchBlackboard", "ProjectileStartOffset",
        ],
        "ActionSpawnToLocation" => &[
            "SpawnData", "SpawnType", "Count", "SpawnRadius", "DeployTime", "SpawnLevelIndex",
            "UseDeploy", "IsEnemy", "IsDeathSpawn", "IsSpawnConstPriority", "SpawnPushback",
            "IgnoreEffects", "UseMorph", "AddToSourceGroup", "SpawnAsClone",
            "InheritPrestigeFromParent", "ParentGOAsSource", "ShareContext",
            "ValidatePlacementAsBuilding", "ActionToRunOnSpawned", "AbsoluteX", "AbsoluteY",
            "RelativeX", "RelativeY", "MirroredX", "MirroredY", "XPositionExpression",
            "YPositionExpression", "OffsetX", "OffsetY", "SpawnTime", "InstigatorAsBuffController",
            "StartPositionZOffset", "TargetExprX", "TargetExprY", "TargetFromContextName",
            "UseScratchBlackboard", "ProjectileStartOffset",
        ],
        "ActionCannonBarrage" => &[
            "BombVerticalOffsets", "BombHorizontalOffsets", "BombAbsoluteHorizontalOffsets",
            "BombAreaEffectObjects", "BombSpellTargetIndicatorClips",
            "BombSpellTargetIndicatorFiles",
        ],
        "ActionCannonProjectileSpawn" => &[
            "BombProjectile", "BombZOffset",
        ],
        "ActionDoPushbackFromInstigator" => &[
            "DirectionMode", "PushbackStrength", "PushRadiusDirectionalOffset",
            "ResetPushbackIfStronger", "DistanceProportinalPush", "IgnorePushbackChecks",
            "ForcedPushback", "PushbackInvisible", "AttackPushback", "GameTagsToDisallowPush",
            "ResetAvoidanceOnTarget", "PushbackDelay", "SuccessActionOnInstigator",
            "FailureActionOnInstigator", "SuccessAction", "FailureAction",
        ],
        _ => return None,
    })
}
