//! The columns each spawn branch reads, and the refusal of a spawn column a branch does not read.

use crsim_tables::JNode;

use super::spawn_defaults;
use crate::battle::data::action_rows::reads;
use crate::battle::data::failure::{Built, Failure};

/// `spawnColumns()`: every column a spawn row may set.
fn spawn_columns() -> &'static [&'static str] {
    reads::reads("ActionSpawn").expect("the spawn columns")
}

/// Refuses a spawn column the branch does not read; `what` names the branch's spawn. On 17.456 a column
/// set to libg's loader default is not refused (see spawn_defaults).
pub(super) fn refuse_unread_spawn(name: &str, f: JNode<'_>, read: &[&str], what: &str, libg: bool) -> Built<()> {
    for column in f.field_names() {
        if spawn_columns().contains(&column)
            && !read.contains(&column)
            && !(libg && spawn_defaults::at_default(f, column)?)
        {
            return Err(Failure::unsupported(format!(
                "{name} spawns {what} and sets {column}, which is not modelled"
            )));
        }
    }
    Ok(())
}

pub(super) const AREA_EFFECT_LOCATION_READS: &[&str] = &[
    "SpawnData",
    "SpawnType",
    "ParentGOAsSource",
    "OffsetX",
    "OffsetY",
    "XPositionExpression",
    "YPositionExpression",
    "UseDeploy",
    "TargetExprX",
    "TargetExprY",
    "ActionToRunOnSpawned",
    "ShareContext",
];

pub(super) const AREA_EFFECT_READS: &[&str] = &[
    "SpawnData",
    "SpawnType",
    "ParentGOAsSource",
    "OffsetX",
    "OffsetY",
    "ActionToRunOnSpawned",
    "ShareContext",
];

pub(super) const PROJECTILE_READS: &[&str] = &[
    "SpawnData",
    "SpawnType",
    "ParentGOAsSource",
    "StartPositionZOffset",
    "TargetExprX",
    "TargetExprY",
    "ActionToRunOnSpawned",
    "TargetFromContextName",
    "UseScratchBlackboard",
    "ProjectileStartOffset",
    "Count",
];
