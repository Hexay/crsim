//! UnitRecords' column classifications. The sets are lookup only, so slices.

pub(super) const UNMODELLED_DEATH_COLUMNS: &[&str] =
    &["DeathSpawnCharacter3", "DeathSpawnIsSameUnit"];

pub(super) const UNMODELLED_DEATH_SPAWN_COLUMNS: &[&str] = &["SpawnLimit"];

pub(super) const UNMODELLED_UNIT_COLUMNS: &[&str] = &[
    "ShieldDiePushback",
    "HideBeforeFirstHit",
    "BuffOnXHP",
    "DashingDamage",
    "DashDistance",
    "AreaEffectOnDash",
    "OnAfterDashAction",
    "ManaGenerateLimit",
    "SpawnProjectile",
];

pub(super) const UNMODELLED_SPAWNER_COLUMNS: &[&str] = &["SpawnPushback", "SpawnConstPriority"];

pub(super) const MODELLED_ROW_TAGS: &[&str] = &[
    "NO_GIANTBUFFER_CHEF_ENCHANTMENT",
    "AVOIDANCE_AS_OBSTACLE",
    "NO_MOVE_ALLOW_ATTRACT",
    "NO_DAMAGE",
    "NO_CHECKCOLLISIONS",
    "UNTARGETABLE",
    "NO_ATTACK",
    "DISABLE_PHYSICAL_INTERACTIONS_WITH_OBJECTS",
    "NO_BUFFS",
];

pub(super) const PRESENTATION_UNIT_COLUMNS: &[&str] = &[
    "StatsTags",
    "AbilityPendingEffect",
    "AppearEffect",
    "AttackStartEffect",
    "AttackStartEffect2",
    "BlueExportName",
    "BlueShieldExportName",
    "BlueTopExportName",
    "BuffWhenNotAttackingEffect",
    "BuffWhenNotAttackingRemoveEffect",
    "ChargeEffect",
    "ContinuousEffect",
    "CrowdEffects",
    "CustomDummyObjectLabelEnd",
    "CustomDummyObjectLabelStart",
    "DamageEffect",
    "DamageEffectSpecial",
    "DamageExportName",
    "DashEffect",
    "DashHitEffect",
    "DashStartEffect",
    "DeathEffect",
    "DeathSpawnDeployBaseAnim",
    "DeployAnimationOverride",
    "DeployBaseAnimExportName",
    "DestroyAtLimitEffect",
    "FileName",
    "HealthBar",
    "HealthBarOffsetY",
    "HealthBarOffsetY2v2Blue",
    "HealthBarOffsetYBlue",
    "HealthBarOffsetYRed",
    "HideEffect",
    "HideHealthbar",
    "IngamePathfindEffect",
    "IngamePathfindStartEffect",
    "IngamePathfindStopEffect",
    "KamikazeEffect",
    "LandingEffect",
    "LoopMoveEffect",
    "MoveEffect",
    "NewHealthBarOffsetXBlue",
    "NewHealthBarOffsetXRed",
    "OnStartingClientActions",
    "PrestigeExportName2",
    "PrestigeExportName3",
    "PrestigeRedExportName",
    "PrestigeRedExportName2",
    "PrestigeRedExportName3",
    "PrefabAsset",
    "PrestigeSWF",
    "ProjectileEffect",
    "ProjectileEffectSpecial",
    "RedExportName",
    "RedShieldExportName",
    "RedTopExportName",
    "ReflectedAttackEffect",
    "ReflectedAttackTargetedEffect",
    "ReflectedAttackTargetedEffectSources",
    "Scale",
    "ShaderFXBase",
    "ShaderFXTop",
    "ShadowCustom",
    "ShadowCustomLow",
    "ShadowScaleX",
    "ShadowScaleY",
    "ShadowSkew",
    "ShadowX",
    "ShadowY",
    "ShieldLostEffect",
    "ShowHealthNumber",
    "SkinType",
    "SpawnCharacterEffect",
    "SpawnDeployBaseAnim",
    "SpawnEffect",
    "SpawnEffectOnce",
    "SpawnPathfindEffect",
    "SpecialAttackRangeForStats",
    "TID",
    "UseAnimator",
    "ShowAsGoodTargetGroupWide",
    "DisableIndependentShowAsGoodTarget",
    "PassBuffFiltersInGroup",
    "ReceiveBuffFiltersFromGroup",
];

pub(super) const INERT_UNIT_COLUMNS: &[&str] = &[
    "Name",
    "Pushback",
    "DeployDelay",
    "LoadAttackEffect1",
    "LoadAttackEffect2",
    "LoadAttackEffect3",
    "LoadAttackEffectReady",
    "FlameEffect1",
    "FlameEffect2",
    "FlameEffect3",
    "TargettedDamageEffect1",
    "TargettedDamageEffect2",
    "TargettedDamageEffect3",
    "DamageLevelTransitionEffect12",
    "DamageLevelTransitionEffect23",
    "VisualHitSpeed",
    "VisualHitSpeed2",
    "VisualHitSpeed3",
    "TargetedHitEffect",
    "TargetEffectY",
    "TargetedEffectVisualPushback",
    "VisualActions",
    "DashFilter",
    "Base",
    "AvoidCountingForBuffAmountStats",
    "VariableDamage2",
    "VariableDamage3",
    "VariableDamageTime1",
    "VariableDamageTime2",
    "MeleePushback2",
    "MeleePushback3",
    "IsMeleePushbackAll2",
    "IsMeleePushbackAll3",
    "WalkingSpeedTweakPercentage",
    "RotateAngleSpeed",
    "HasRotationOnTimeline",
    "AttackStateCount",
    "TryToFinishAttackAnimation",
    "TryToFinishAttackAnimationBeforeNextAttack",
    "DontStopMoveAnim",
    "AttackShakeTime",
    "LoopingFilter",
    "CustomSpawnFilter",
    "CustomCloneFilter",
    "AnimationsKeepLastFrame",
    "AttachedCharacter",
    "AttachedCharacterHeight",
    "AttachedCharacterOffsetY",
    "AttachedCharacterOffsetYBlue",
    "AttachedCharacterOffsetYRed",
    "CustomAnimationPostfix",
    "TurretMovement",
    "BlueShadowExportName",
    "RedShadowExportName",
    "AttackDashTime",
    "DeployTimeChangesDeployAnim",
    "TempResurrect",
    "ResurrectParameters",
    "ResurrectFlyingEffect",
    "ResurrectGainChargeEffect",
    "ResurrectChargeFilter",
    "DisableMeleeAeoDamageEffect",
    "DeathSpawnCharacterIgnoreEffect",
];

pub(super) const PENDING_UNIT_COLUMNS: &[&str] = &[];

pub(super) const PRESENTATION_ABILITY_COLUMNS: &[&str] = &[
    "TID",
    "TID_INFO",
    "IconExportName",
    "IconSWF",
    "PopoverIconExportName",
    "PopoverIconFileName",
    "OutOfChargesTID",
    "Stats",
    "StatsTags",
    "HideChargesTextField",
    "KeepIconEvenWhenOutOfCharges",
    "CanBePreCasted",
    "DeployedClip",
    "DeployedEffect",
    "DeployedEffectAbsolutePositionToParent",
    "ResurrectGainChargeEffect",
    "ResurrectHealthBar",
    "ResurrectChargeFilter",
];

pub(super) const INERT_ABILITY_COLUMNS: &[&str] = &[
    "Name",
    "OnDeathAction",
    // 17.456: only bumps the leader's battle-stats tracker (0x12ca4d4 → 0x1021750), which the logic never reads.
    "CountsAsAbilityActivation",
];

pub(super) const PENDING_ABILITY_COLUMNS: &[&str] = &[];

pub(super) const ATTACK_ACTION_CLASSES: &[&str] = &[
    "ActionSpawn",
    "ActionMegaKnightUppercut",
    "ActionSpawnResetableAeO",
    "ActionSetVariable",
    "ActionGroup",
];

/// 17.456 only (16.635.8 census parity): recorded Firecracker_crazy_3 and ZapMachine_crazy_2 battles.
pub(super) const ATTACK_ACTION_CLASSES_17456: &[&str] = &["ActionKnockback", "ActionChangeGameObjectData"];

pub(super) const CHARGE_ACTION_CLASSES: &[&str] = &["ActionDamagingPushBack"];

/// 17.456 only: DarkPrince_crazy_2 (a recorded battle); DarkPrince_crazy_1's bat interval.
pub(super) const CHARGE_ACTION_CLASSES_17456: &[&str] = &["ActionSetShield", "ActionInterval"];

pub(super) const SEQUENCE_ENTRY_FIELDS: &[&str] = &[
    "Damage",
    "Projectile",
    "VariableDamageTime",
    "HitSpeedMultiplier",
    "CustomRange",
    "CustomSightRange",
    "CustomMinimunRange",
    "CustomProjectileStartZ",
    "CustomProjectileStartRadius",
    "MeleePushback",
    "IsMeleePushbackAll",
    "DoAttackAction",
    "CustomFirstProjectile",
    "CustomMultipleTargets",
    "CustomRememberMultipleTargets",
    "CustomOnAttackAction",
    "AttackStartDelay",
    "CustomBuffOnDamage",
    "CustomBuffOnDamageTime",
    "AdditionalOnNormalAttackAction",
    "AdditionalOnSpecialAttackAction",
    "DamageSpecialOverride",
];

pub(super) const PRESENTATION_SEQUENCE_ENTRY_FIELDS: &[&str] = &[
    "AttackStartEffect",
    "CustomOnKillDeathEffectOverride",
    "DamageEffect",
    "DisableAttackAnimationFrameMatching",
    "FlameEffect",
    "StatsTags",
    "TargettedDamageEffect",
    "VisualHitSpeed",
];

/// The attack sequence modes by name; any other name is 0.
pub(super) fn sequence_mode(name: &str) -> i32 {
    match name {
        "None" => 0,
        "StaticLoop" => 1,
        "HittimeLoop" => 2,
        "Hittime" => 3,
        "Manual" => 4,
        _ => 0,
    }
}

pub(super) const UNMODELLED_ABILITY_COLUMNS: &[&str] =
    &["BuffRadius", "MorphTarget", "ActivationSpawnDeployTime"];
