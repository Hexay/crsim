//! AreaEffectRecords' tests of a hit action's rows, its tags and its typed damage.

use crsim_tables::battle::data::game_action::GameAction;
use crsim_tables::battle::data::game_row::GameRow;
use crsim_tables::battle::data::game_tables::GameTables;
use crsim_tables::num_parse::trim;

use super::DAMAGE_TYPE_FIELDS;
use crate::battle::data::battle_records::BattleRecords;
use crate::battle::data::failure::Built;
use crate::battle::unit::area_damage_type::AreaDamageType;

/// The sub-action rows a group or select names, each looked up in order, stopping
/// at the first that fails `test`.
fn all_parts(
    tables: &GameTables,
    row: &GameAction,
    test: impl Fn(&GameAction) -> bool,
) -> Built<bool> {
    for part in row.fields().path("SubActions").elements() {
        if !test(tables.action(&part.path("action").as_text())?) {
            return Ok(false);
        }
    }
    Ok(true)
}

fn spawns_buff(row: &GameAction) -> bool {
    row.class_type == "ActionSpawn" && row.fields().path("SpawnType").as_text_or("") == "BuffType"
}

/// Whether a hit action is a taunt, or a group whose every part is a taunt.
pub(super) fn taunt_group(tables: &GameTables, action: &str) -> Built<bool> {
    let row = tables.action(action)?;
    if row.class_type == "ActionTaunt" {
        return Ok(true);
    }
    if row.class_type != "ActionGroup" {
        return Ok(false);
    }
    all_parts(tables, row, |sub| sub.class_type == "ActionTaunt")
}

/// Whether an action row spawns buffs only: a buff spawn, or a group whose every part is one.
pub(super) fn buff_spawn_group(tables: &GameTables, action: &str) -> Built<bool> {
    let row = tables.action(action)?;
    if row.class_type == "ActionSpawn" {
        return Ok(row.fields().path("SpawnType").as_text_or("") == "BuffType");
    }
    if row.class_type != "ActionGroup" {
        return Ok(false);
    }
    all_parts(tables, row, spawns_buff)
}

/// Whether a hit action is a select whose every part spawns a buff.
pub(super) fn buff_select(tables: &GameTables, action: &str) -> Built<bool> {
    let row = tables.action(action)?;
    if row.class_type != "ActionSelect" || row.fields().path("SubActions").is_empty() {
        return Ok(false);
    }
    all_parts(tables, row, spawns_buff)
}

/// Whether every tag a row lists only keeps its pushback from being shown.
pub(super) fn presentation_tags(row: &GameRow) -> Built<bool> {
    for tag in row.string("Tags")?.split(',') {
        if !tag.chars().all(char::is_whitespace) && trim(tag) != "NO_AOE_PUSHBACK_VFX" {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The damage type a filter form row deals, from its Damage column; None for none. A type not
/// read, or one setting a field beyond DAMAGE_TYPE_FIELDS, is refused by Damage.
pub(super) fn area_damage_type(
    records: &BattleRecords,
    row: &GameRow,
    unmodelled: &mut Vec<String>,
) -> Built<Option<AreaDamageType>> {
    let Some(damage_type) = records.damage_type(row.value("Damage"))? else {
        return Ok(None);
    };
    if !damage_type.read()
        || !damage_type
            .fields
            .iter()
            .all(|f| DAMAGE_TYPE_FIELDS.contains(&f.as_str()))
    {
        unmodelled.push("Damage".into());
        return Ok(None);
    }
    Ok(Some(AreaDamageType {
        name: damage_type.name.clone(),
        base_damage: damage_type.base_damage()?,
        tower_damage: damage_type.tower_damage(AreaDamageType::NO_TOWER_DAMAGE)?,
        building_damage: damage_type.building_damage(AreaDamageType::NO_TOWER_DAMAGE)?,
    }))
}
