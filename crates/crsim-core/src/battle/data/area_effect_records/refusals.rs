//! The second half of AreaEffectRecords.areaEffect: the shape read and what a built row refuses.

use crsim_tables::battle::data::game_row::GameRow;
use crsim_tables::battle::data::game_tables::GameTables;

use super::actions::{buff_select, buff_spawn_group, taunt_group};
use super::shapes::{filter_shape, shaped};
use crate::battle::data::client_17_456;
use crate::battle::data::failure::Built;
use crate::battle::data::row_reader::sets;
use crate::battle::unit::area_effect_data::AreaEffectData;

fn refuse(unmodelled: &mut Vec<String>, column: &str) {
    unmodelled.push(column.to_owned());
}

/// Reads the row's shape and lists, in a fixed observable order, every column a built row refuses.
pub(super) fn refuse_unmodelled(
    tables: &GameTables,
    row: &GameRow,
    mut data: AreaEffectData,
    unmodelled: &mut Vec<String>,
) -> Built<AreaEffectData> {
    if data.shaped && data.filter_hits {
        data = filter_shape(tables, data, &row.string("Shape")?, unmodelled)?;
    } else if data.shaped {
        data = shaped(tables, data, &row.string("Shape")?, unmodelled)?;
        // A shaped row's damage type is read only by its hits' damage; a row without damage
        // still marks the column read.
        if data.damage == 0 {
            row.has("DamageType");
        } else if data.shape_radius >= 1 && sets(row, "DamageType") {
            data.damage_type = Some(row.string("DamageType")?);
        } else if data.shape_radius >= 1 {
            refuse(unmodelled, "Shape");
        }
    }
    let class_is = |class: &str| -> Built<bool> {
        Ok(match &data.on_hit_action {
            Some(action) => tables.action(action)?.class_type == class,
            None => false,
        })
    };
    let cloning = class_is("ActionClone")?;
    let buff_spawns = match &data.on_hit_action {
        Some(action) => buff_spawn_group(tables, action)?,
        None => false,
    };
    let taunt = match &data.on_hit_action {
        Some(action) => taunt_group(tables, action)?,
        None => false,
    };
    let poison = class_is("ActionBlowdartGoblinEvoDamage")?;
    let by_team = data.on_hit_action.is_some() && data.shaped && class_is("ActionFilterByEnemy")?;
    let circle_buffs = match &data.on_hit_action {
        Some(action) if data.shaped && data.shape_radius >= 1 => buff_select(tables, action)?,
        _ => false,
    };
    if data.on_hit_action.is_some()
        && !data.filter_hits
        && !(data.cloning && cloning)
        && !(!data.cloning && !data.shaped && (buff_spawns || taunt || poison))
        && !by_team
        && !circle_buffs
    {
        refuse(unmodelled, "OnHitAction");
    }
    if data.one_hit_per_target && data.on_hit_action.is_none() && !data.filter_hits {
        refuse(unmodelled, "OneHitPerTarget");
    }
    if data.on_hit_self_action.is_some() && !data.filter_hits {
        refuse(unmodelled, "OnHitSelfAction");
    }
    if data.expire_on_trigger && !data.filter_hits {
        refuse(unmodelled, "ExpireOnTrigger");
    }
    if sets(row, "FollowBehaviour") && !data.follows_parent && !data.follows_target {
        refuse(unmodelled, "FollowBehaviour");
    }
    // A row without a Shape hits by its air and ground switches whatever filter it names; one
    // with neither switch and a filter would choose by the filter alone, which is not modelled.
    if !data.shaped
        && !data.filter_hits
        && sets(row, "Filter")
        && !data.hits_air
        && !data.hits_ground
    {
        refuse(unmodelled, "Filter");
    }
    if data.filter_hits {
        filter_form(&data, unmodelled);
    } else {
        // The push columns beyond its distance are read only by the filter form's hit pass.
        if data.pushback_all {
            refuse(unmodelled, "PushbackAll");
        }
        if data.relative_pushback {
            refuse(unmodelled, "RelativePushback");
        }
        if data.continuous_pushback {
            refuse(unmodelled, "ContinuousPushback");
        }
    }
    if data.cloning && !data.filter_hits && (!cloning || data.damage != 0 || data.buff.is_some()) {
        refuse(unmodelled, "Clone");
    }
    if !data.target_projectiles && !data.filter_hits {
        refuse(unmodelled, "TargetProjectiles");
    }
    if data.projectile.is_some() && !data.filter_hits {
        // A start height of -1 launches from the area effect's source, which no row carried does.
        if data.projectile_start_height == -1 {
            refuse(unmodelled, "ProjectileStartHeight");
        }
        // Without HitBiggestTargets every projectile from the second hit on is spread by two
        // battle draws; no shipped row has two hits without it.
        let life_hits = if data.hit_speed_ms == 0 {
            1
        } else {
            data.life_duration_ms.wrapping_div(data.hit_speed_ms)
        };
        if !data.hit_biggest_targets && life_hits >= 2 {
            refuse(unmodelled, "Projectile");
        }
    }
    // Without SpawnRandomizeSequence the spawner turns each direction by a fixed step (17.456: reach.rs).
    if data.spawn_character.is_some()
        && !data.spawn_randomize_sequence
        && !client_17_456::plays(tables.version())
    {
        refuse(unmodelled, "SpawnCharacter");
    }
    Ok(data)
}

/// Refuses for the filter form a projectile launched from the area effect's source.
fn filter_form(data: &AreaEffectData, unmodelled: &mut Vec<String>) {
    if data.projectile.is_some() && data.projectile_start_height < 0 {
        refuse(unmodelled, "ProjectileStartHeight");
    }
}
