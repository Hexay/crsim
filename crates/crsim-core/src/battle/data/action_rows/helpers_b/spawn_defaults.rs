//! libg's spawn-row loader defaults (17.456 `FUN_011c2f6c`, LogicActionSpawnData_load): a column set to
//! its loader default reads exactly as the column left out.

use crsim_tables::JNode;

use crate::battle::data::action_rows::fields::{bool, integer};
use crate::battle::data::failure::Built;

enum Default {
    Flag(bool),
    Int(i32),
}

const DEFAULTS: &[(&str, Default)] = &[
    ("AddToSourceGroup", Default::Flag(false)),
    ("IgnoreEffects", Default::Flag(false)),
    ("InheritPrestigeFromParent", Default::Flag(false)),
    ("InstigatorAsBuffController", Default::Flag(false)),
    ("IsDeathSpawn", Default::Flag(true)),
    ("IsEnemy", Default::Flag(false)),
    ("IsSpawnConstPriority", Default::Flag(false)),
    ("ParentGOAsSource", Default::Flag(false)),
    ("ShareContext", Default::Flag(false)),
    ("SpawnAsClone", Default::Flag(false)),
    ("SpawnPushback", Default::Flag(false)),
    ("UseDeploy", Default::Flag(false)),
    ("UseMorph", Default::Flag(false)),
    ("UseScratchBlackboard", Default::Flag(false)),
    ("ValidatePlacementAsBuilding", Default::Flag(false)),
    ("Count", Default::Int(1)),
    ("DeployTime", Default::Int(0)),
    ("OffsetX", Default::Int(0)),
    ("OffsetY", Default::Int(0)),
    ("ProjectileStartOffset", Default::Int(0)),
    ("SpawnLevelIndex", Default::Int(-1)),
    ("SpawnRadius", Default::Int(0)),
    ("SpawnTime", Default::Int(0)),
    ("StartPositionZOffset", Default::Int(0)),
];

/// Whether `f` sets `column` to the value libg's loader defaults it to.
pub(super) fn at_default(f: JNode<'_>, column: &str) -> Built<bool> {
    Ok(match DEFAULTS.iter().find(|(c, _)| *c == column) {
        Some((_, Default::Flag(value))) => bool(f, column)? == *value,
        Some((_, Default::Int(value))) => integer(f, column)? == *value,
        None => false,
    })
}
