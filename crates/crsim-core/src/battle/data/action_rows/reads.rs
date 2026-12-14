//! ActionRows' column sets: the shared, presentation, resolved and inert ones, and READS, the
//! columns each class reads besides the shared ones (generated; unions and set constants are
//! inlined).

pub const SHARED: &[&str] = &[
    "ClassType", "ActionDelay", "UpdatePhase", "Singleton", "NextAction", "NextActionWait",
    "GameTagsToSet", "ExecuteIfTrue", "ForceStopIfTrue", "ActionPausedIfTrue",
    "AbortIfInstigatorDies",
];

pub const PRESENTATION: &[&str] = &[
    "StatsTags",
];

pub const RESOLVED: &[&str] = &[
    "Base",
];

pub const INERT: &[&str] = &[
    "ActionAnimatorLayer", "ActionAddHealthBarPart", "ActionVisualActionGroup",
    "ChampionLogicAbilityButtonAnimatorData",
];

/// `READS.get(classType)`; the second half of the map is in `reads_more.rs`.
pub fn reads(class_type: &str) -> Option<&'static [&'static str]> {
    Some(match class_type {
        "ActionGroup" => &[
            "SubActions", "SubActionsDelay", "ContextMode",
        ],
        "ActionWriteInstigatorInfoToContext" => &[
            "HitpointsKey", "ShieldHitpointsKey", "HitpointsLevelIndex", "UseScratch",
        ],
        "ActionBlackboardSetInt" => &[
            "Key", "Value", "UseScratch",
        ],
        "ActionAddGameObjectToContextList" => &[
            "Key", "UseScratch",
        ],
        "ActionOverrideProjectileSpeed" => &[
            "SpeedOverride",
        ],
        "ActionWriteResolverResultToContext" => &[
            "Resolver", "UseScratchBlackboard", "UseDefaultValue", "DefaultValue", "ResultName",
        ],
        "ActionContextToVariable" => &[
            "BlackboardKey", "OutputVariable", "UseScratch", "DefaultValue",
        ],
        "ActionResetPath" => &[],
        "ActionSetTargetFromContext" => &[
            "Key", "UseScratch", "EvenWithCombatComponentDisabled", "AllowInvalidTarget",
        ],
        "ActionResetTarget" => &[],
        "ActionAbilityDelivered" => &[],
        "ActionUseAbility" => &[],
        "ActionProjectileDeflected" => &[],
        "ActionBarbBarrelHeroReRoll" => &[
            "OffsetY", "DeployDuration", "SpawnDelay", "ReRollProjectile",
            "GameTagsToSetWhileOnReRolling", "OnReRollStartAction", "OnReRollEndAction",
            "OnDeflectedAction", "ReSpawnDeployBaseAnim", "HideHealthbarWhileRolling",
            "TargetIndicatorBarrelScale", "TargetIndicatorUsesBarrelVersion",
            "TargetIndicatorOffsetX", "TargetIndicatorOffsetY", "TargetIndicatorFileName",
            "TargetIndicatorEffectName",
        ],
        "ActionChefTower" => &[
            "StartCookingDelay", "ContributionNeeded", "ContributionBaseline", "ContributionIdle",
            "ContributionAttacking", "ContributionDestroyed", "TargetFilter",
            "MinCurrentHpThreshold", "MinCurrentHpPercentageThreshold", "MinMaxHpThreshold",
            "DeprioritizeBuffed", "BuffProjectile", "PancakeThrowDelay", "PancakeStartOffset",
            "PancakeThrowDelayTreshold", "WaitPancakeThrowAfterAttackTime",
            "FinishWhenBothTowersLost", "ContributionPercentForAltAnimation", "IndicatorFileName",
            "IndicatorExportName", "IndicatorOffsetYBlue", "IndicatorOffsetYRed", "AIStateName",
            "HoldFullBarTime", "PancakeThrowDuration",
        ],
        "ActionSelect" => &[
            "SubActions", "Condition", "PerActionConditions", "PassOptionalActionDelay",
        ],
        "ActionFilter" => &[
            "Condition", "OnTrueAction", "OnFalseAction",
        ],
        "ActionRunOnInstigator" => &[
            "ActionToExecute",
        ],
        "ActionRunActionOnShooter" => &[
            "ActionToExecute",
        ],
        "ActionRunOnAttached" => &[
            "ActionToRun",
        ],
        "ActionRunActionOnResolvedGameObjects" => &[
            "Resolver", "Amount", "RunActionsOnSelf", "Action",
            "ActionToRunOnSelfIfNoObjectsFound",
        ],
        "ActionWaitToActivate" => &[
            "Condition", "OnActivateAction",
        ],
        "ActionWithDuration" => &[
            "ActionDuration",
        ],
        "ActionEnabbleHPBarConditionForDuration" => &[
            "ActionDuration", "Condition", "ContainerName", "RequestShowBadge",
            "RequestShowHealthIndicator",
        ],
        "ActionActivateOnCardDeploy" => &[
            "CardGroup", "EvaluateDeployedCard", "OnActivateAction", "ElixirCost",
        ],
        "ActionRunOnCardDeploy" => &[
            "AcceptedOwners", "ActionToRunOnAcceptedCard",
        ],
        "ActionClaimLocksOnResolvedGameObjects" => &[
            "Resolver", "Amount", "LockDurationExpression", "ResultKey",
        ],
        "ActionRunActionOnObjectsInContext" => &[
            "Key", "ActionToExecute",
        ],
        "ActionArcPullToPosition" => &[
            "DestinationMode", "LandingSpread", "RequirePositionLock", "XPositionExpression",
            "YPositionExpression", "TimeExpression", "SpreadRadiusExpression", "TargetListKey",
            "OnPullStartAction", "OnLandingAction", "AvoidWaterOnLanding",
            "AvoidBlockedTilesOnLanding", "PeakHeight", "PeakHeightCap",
        ],
        "ActionChampionAbilityData" => &[
            "AllowDynamicReassignments",
        ],
        "ActionRunActionIfUnitGroupContains" => &[
            "Action", "ActionIfNoMatch", "ObjectFilter",
        ],
        "ActionRunOnMatchingUnitsInGroup" => &[
            "ObjectFilter", "ActionToRun", "MaxRange",
        ],
        "ActionTimerQuest" => &[
            "Intervals", "IntervalStartAt", "StartTimerDelay", "MaxResets", "UpgradeBarIfTrue",
            "AmountToIncreaseOnUpgradeBarList", "OnIntervalReachedAction",
            "OnMaxResetsReachedAction", "Type", "AffectedByHitSpeed", "BarIndicatorName",
            "BarNamesList", "ContainerName", "ExportNameAtFull", "InvertBar",
            "OpponentVisualInterval",
        ],
        "ActionMiniPekkaHeroQuest" => &[
            "Intervals", "IntervalStartAt", "StartTimerDelay", "MaxResets", "UpgradeBarIfTrue",
            "AmountToIncreaseOnUpgradeBarList", "OnIntervalReachedAction",
            "OnMaxResetsReachedAction", "Type", "AffectedByHitSpeed", "BarIndicatorName",
            "BarNamesList", "ContainerName", "ExportNameAtFull", "InvertBar",
            "OpponentVisualInterval", "AbilityButtonStartLabel", "AbilityButtonEndLabel",
            "AbilityButtonTextFieldValues",
        ],
        "ActionOverrideAbilityButtonState" => &[
            "ChampionCharacterData", "StateToSet", "ResetCharges", "Persistent", "ApplyImmediate",
            "EnableChampionHighlight",
        ],
        "ActionReadyChampionAbility" => &[
            "ReadyAbility", "ForceCooldown", "RecoverCharge", "AbilityCanResetAfter",
        ],
        "ActionGoblinsteinAbility" => &[
            "ConnectedCharacterGameTagsToSetDutingTether", "GameTagsToSetDutingTether",
            "OnTetherActivationAction", "OnTetherActivationActionOnConnectedUnit",
            "TetherDuration", "TetherWidth", "TetherDamage", "TetherCrownTowerDamage",
            "TetherHitInterval", "TetherDamageTargets", "TetherHitAction",
            "TetherHitActionInterval", "DeathAreaEffectData", "TetherEffect", "TetherTargetEffect",
            "TetherTargetEffectMaxPerFrame", "TetherTargetEffectOffset", "TetherVolumeEffect",
            "TetherVolumeEffectDistance",
        ],
        "ActionInterval" => &[
            "Interval", "StartCounterAt", "MaxRepetitions", "ActionToExecute", "PauseTag",
            "AffectedByHitSpeed", "AffectedBySpawnSpeed",
        ],
        "ActionFlipFlop" => &[
            "Condition", "ActivationTime", "DeactivationTime", "OnActivatedAction",
            "OnDeactivatedAction",
        ],
        "ActionSetVariable" => &[
            "Variable", "Value",
        ],
        "ActionSetShield" => &[
            "ShieldPercent",
        ],
        "ActionSetInstantHit" => &[],
        "ActionRunActionAtHealth" => &[
            "HealthPercentages", "Actions",
        ],
        "ActionGoblinDrillEvoRelocate" => &[
            "UseDistanceBasedPositioning", "StepsToMove", "HideTime", "SpawnCharacterOnHide",
            "SpawnCharacterOnHideCounts", "SpawnCharacterOnReappear",
            "SpawnCharacterOnReappearCounts", "OnHideEffect", "OnReappearEffect",
            "TargetEffectList", "HideHpThresholds", "FirstAppearAction", "ReappearActions",
            "HideActions", "SpawnCharacterDeployTime", "SpawnCharaterRadius",
        ],
        "ActionHeal" => &[
            "Value", "MaxOverHealPercent", "BaseValue", "HealData",
        ],
        "ActionKill" => &[
            "OnKillAction",
        ],
        "ActionMorph" => &[
            "MorphData", "MorphType",
        ],
        "ActionSetAttackSequenceIndex" => &[
            "AttackIndex", "SetEvenIfCombatDisabled", "ResetRealHitStarted",
        ],
        "ActionChangeGameObjectData" => &[
            "NewCharacterData", "ResetTarget", "NewProjectileData",
        ],
        "ActionExecutionerEvoProjectile" => &[
            "Damage", "StrongDamage", "StrongDamageRange", "FirstStrongHitPushback",
            "StrongHitAction", "HitAction", "hitAction",
        ],
        "ActionRollingProjectile" => &[
            "TargetFilter", "Speed", "DistanceY", "DistanceX", "Radius", "BuffOnHit", "BuffTime",
        ],
        "ActionCaptureCharacter" => &[
            "CaptureRadius", "DamagePerHit", "HitFrequency", "NumberOfUnitsToCapture",
            "CapturePriority", "TargetFilter", "DragDelay", "CaptureDragTime", "HideDistance",
            "CaptureCooldown", "PullCenterOffsetX", "PullCenterOffsetY", "HideAction",
            "TimePausedWhenGrabbing", "OnFirstCaptureAction", "OnCaptureAction",
            "ActionOnCapturedObject", "BuffDuringCapture", "HeightModifier", "HeightModifierCap",
            "PullEndClipExportName", "PullFileName", "PullStartEffect", "StretchingClipExportName",
            "PullEndClipScale", "StretcingClipWidthScale", "GrabPointOffset",
            "PullEndIdleStartFrame", "PullEndIdleEndFrame", "PullEndGrabStartFrame",
            "PullEndGrabEndFrame", "PullGrabEffect", "PullCompleteEffect",
            "CaptureAnimationStartLabel", "CaptureAnimationEndLabel", "CaptureAnimationPriority",
            "IdleAnimationStartLabel", "IdleAnimationEndLabel",
        ],
        "ActionHide" => &[
            "Duration", "StopWhenHiderDies", "HealthBarYOffset",
        ],
        "ActionRunActionOnInstigatorDeath" => &[
            "ActionToRun",
        ],
        "ActionRunActionOnTroopDestroyed" => &[
            "ActionToRun", "TroopFilter", "MatchOnlyOwnSpawnedTroops",
            "MatchOnlyFromSameOwnerIndex", "MaxTriggerCount", "MaxRange", "MatchName",
        ],
        "ActionSoulDrain" => &[
            "ConstantFlightDuration", "ActionOnTargetReached", "Effect", "SecondaryEffect",
            "EffectAbsolutePositionToParent", "SecondaryEffectAbsolutePositionToParent",
            "LoopEffect", "LoopSecondaryEffect", "PivotName", "CharacterPosAsStart",
            "UseLerpForSouls", "MinVisualWaitTime", "MaxVisualWaitTime", "MinWobble", "MaxWobble",
            "FlipPivotOffsetIfTopBottom",
        ],
        "ActionTaunt" => &[
            "ResetsOnDistance", "ResetOnExpiration", "AllowBuildingRetargeting", "FalloffDelay",
            "ValidDuration", "ValidTargetBuff", "InvalidDuration", "InvalidTargetBuff",
            "CrownTowerDuration", "CrownTowerBuff", "RemoveBuffOnDeath",
        ],
        "ActionLumberjackGhostWaitUntilLooseBuff" => &[
            "BuffToConsider", "BuffOverride", "ActionToExecute", "Delay", "PortalTimer",
            "OnAboutToDieAction",
        ],
        "ActionRunActionListOnObjectsInShapeWithPrio" => &[
            "OncePerTarget", "TargetSelectionMode", "TargetFilter", "Delays", "Shape",
            "WaitForTarget", "MaxWaitTimeForTarget", "PauseTags",
            "ParentAsInstigatorForSelfActions", "Actions", "OnFinishedAction",
            "ActionOnSelfWhenTriggered", "ActionOnSelfWhenTriggeredLeft",
            "ActionOnSelfWhenTriggeredRight",
        ],
        _ => return super::reads_more::reads(class_type),
    })
}
