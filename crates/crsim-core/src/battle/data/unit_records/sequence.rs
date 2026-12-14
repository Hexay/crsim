//! A row's attack sequence as the loader builds it (UnitRecords.attackSequence and its entries).

use std::sync::Arc;

use crsim_tables::JNode;
use crsim_tables::battle::data::game_row::GameRow;

use super::columns::sequence_mode;
use crate::battle::data::battle_records::BattleRecords;
use crate::battle::data::failure::Built;
use crate::battle::data::row_reader::action_name_of;
use crate::battle::projectile::projectile_data::ProjectileData;
use crate::battle::unit::attack_sequence::{AttackSequence, Entry};

/// The order is the AttackSequence column, the mode read only when it has an element (an empty
/// name giving 1). An AttackSequenceList gives one entry per element; else entry 0 is the row's
/// own columns, entries 1 and 2 the numbered ones with an order, or, without one, joined while
/// the last has a variable damage time, the first of them making the mode 3.
pub(super) fn attack_sequence(records: &BattleRecords, row: &GameRow) -> Built<AttackSequence> {
    let mut order: Vec<i32> = row.ints("AttackSequence")?;
    let mut mode = 0;
    if !order.is_empty() {
        let name = row.string("AttackSequenceMode")?;
        mode = if name.is_empty() {
            1
        } else {
            sequence_mode(&name)
        };
    }
    let mut entries = Vec::new();
    if let Some(list) = row.value("AttackSequenceList")
        && list.is_array()
        && !list.is_empty()
    {
        for element in list.elements() {
            entries.push(list_entry(records, row, element)?);
        }
        if order.is_empty() {
            order.push(0);
        }
        return Ok(AttackSequence {
            mode,
            order,
            entries,
        });
    }
    entries.push(entry(
        records,
        row.int_value("Damage")?,
        &row.string("Projectile")?,
        row.int_value("VariableDamageTime1")?,
        row.int_value("MeleePushback")?,
        row.bool("IsMeleePushbackAll")?,
    )?);
    if !order.is_empty() {
        entries.push(numbered(records, row, 2)?);
        entries.push(numbered(records, row, 3)?);
        return Ok(AttackSequence {
            mode,
            order,
            entries,
        });
    }
    order.push(0);
    for n in 2..=3 {
        if entries[entries.len() - 1].variable_damage_time < 1 {
            break;
        }
        entries.push(numbered(records, row, n)?);
        order.push(n - 1);
        if n == 2 {
            mode = 3;
        }
    }
    Ok(AttackSequence {
        mode,
        order,
        entries,
    })
}

/// The entry the columns numbered n make; the third has no variable damage time.
fn numbered(records: &BattleRecords, row: &GameRow, n: i32) -> Built<Entry> {
    entry(
        records,
        row.int_value(&format!("VariableDamage{n}"))?,
        &row.string(&format!("Projectile{n}"))?,
        if n < 3 {
            row.int_value(&format!("VariableDamageTime{n}"))?
        } else {
            0
        },
        row.int_value(&format!("MeleePushback{n}"))?,
        row.bool(&format!("IsMeleePushbackAll{n}"))?,
    )
}

fn projectile_or_none(records: &BattleRecords, name: &str) -> Built<Option<Arc<ProjectileData>>> {
    if name.is_empty() {
        Ok(None)
    } else {
        Ok(Some(records.projectile(name)?))
    }
}

/// An entry of the five columns the row's own and numbered entries carry, the rest defaults.
fn entry(
    records: &BattleRecords,
    damage: i32,
    projectile: &str,
    variable_damage_time: i32,
    melee_pushback: i32,
    melee_pushback_all: bool,
) -> Built<Entry> {
    Ok(Entry {
        damage,
        projectile: projectile_or_none(records, projectile)?,
        variable_damage_time,
        hit_speed_multiplier: 100,
        custom_range: -1,
        custom_sight_range: -1,
        custom_minimum_range: -1,
        custom_projectile_start_z: -1,
        custom_projectile_start_radius: -1,
        melee_pushback,
        melee_pushback_all,
        do_attack_action: None,
        custom_first_projectile: None,
        custom_multiple_targets: -1,
        custom_remember_multiple_targets: -1,
        custom_on_attack_action: None,
        attack_start_delay: 0,
        custom_buff_on_damage: None,
        custom_buff_on_damage_time: Entry::ROW_BUFF_ON_DAMAGE_TIME,
        additional_on_normal_attack_action: None,
        additional_on_special_attack_action: None,
        damage_special_override: Entry::ROW_DAMAGE,
    })
}

/// An entry of an AttackSequenceList element, with the entry columns' defaults; a Damage left
/// out reads ROW_DAMAGE, the row's own damage.
fn list_entry(records: &BattleRecords, row: &GameRow, element: JNode<'_>) -> Built<Entry> {
    let column = "AttackSequenceList";
    row.table_element(column, element)?;
    let projectile = row.text_field(column, element, "Projectile")?;
    let first = row.text_field(column, element, "CustomFirstProjectile")?;
    let buff = row.text_field(column, element, "CustomBuffOnDamage")?;
    Ok(Entry {
        damage: row.int_field(column, element, "Damage", Entry::ROW_DAMAGE)?,
        projectile: projectile_or_none(records, &projectile)?,
        variable_damage_time: row.int_field(column, element, "VariableDamageTime", 0)?,
        hit_speed_multiplier: row.int_field(column, element, "HitSpeedMultiplier", 100)?,
        custom_range: row.int_field(column, element, "CustomRange", -1)?,
        custom_sight_range: row.int_field(column, element, "CustomSightRange", -1)?,
        custom_minimum_range: row.int_field(column, element, "CustomMinimunRange", -1)?,
        custom_projectile_start_z: row.int_field(column, element, "CustomProjectileStartZ", -1)?,
        custom_projectile_start_radius: row.int_field(
            column,
            element,
            "CustomProjectileStartRadius",
            -1,
        )?,
        melee_pushback: row.int_field(column, element, "MeleePushback", 0)?,
        melee_pushback_all: row.bool_field(column, element, "IsMeleePushbackAll", false)?,
        do_attack_action: action_name_of(
            row.name(),
            "DoAttackAction",
            Some(element.path("DoAttackAction")),
        )?,
        custom_first_projectile: projectile_or_none(records, &first)?,
        custom_multiple_targets: row.int_field(column, element, "CustomMultipleTargets", -1)?,
        custom_remember_multiple_targets: row.int_field(
            column,
            element,
            "CustomRememberMultipleTargets",
            -1,
        )?,
        custom_on_attack_action: action_name_of(
            row.name(),
            "CustomOnAttackAction",
            Some(element.path("CustomOnAttackAction")),
        )?,
        attack_start_delay: row.int_field(column, element, "AttackStartDelay", 0)?,
        custom_buff_on_damage: (!buff.is_empty()).then_some(buff),
        custom_buff_on_damage_time: row.int_field(
            column,
            element,
            "CustomBuffOnDamageTime",
            Entry::ROW_BUFF_ON_DAMAGE_TIME,
        )?,
        additional_on_normal_attack_action: action_name_of(
            row.name(),
            "AdditionalOnNormalAttackAction",
            Some(element.path("AdditionalOnNormalAttackAction")),
        )?,
        additional_on_special_attack_action: action_name_of(
            row.name(),
            "AdditionalOnSpecialAttackAction",
            Some(element.path("AdditionalOnSpecialAttackAction")),
        )?,
        damage_special_override: row.int_field(column, element, "DamageSpecialOverride", Entry::ROW_DAMAGE)?,
    })
}
