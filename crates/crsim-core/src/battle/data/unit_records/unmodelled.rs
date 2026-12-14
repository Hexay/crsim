//! The unmodelled-column checks of a unit's row, its death's, and its sight clip.

use crsim_tables::JNode;
use crsim_tables::battle::data::game_row::GameRow;
use crsim_tables::battle::data::game_tables::GameTables;
use crsim_tables::num_parse::trim;

use super::columns::{
    ATTACK_ACTION_CLASSES, ATTACK_ACTION_CLASSES_17456, CHARGE_ACTION_CLASSES,
    CHARGE_ACTION_CLASSES_17456, INERT_UNIT_COLUMNS, MODELLED_ROW_TAGS, PENDING_UNIT_COLUMNS,
    PRESENTATION_SEQUENCE_ENTRY_FIELDS, PRESENTATION_UNIT_COLUMNS, SEQUENCE_ENTRY_FIELDS,
    UNMODELLED_DEATH_COLUMNS, UNMODELLED_DEATH_SPAWN_COLUMNS, UNMODELLED_SPAWNER_COLUMNS,
    UNMODELLED_UNIT_COLUMNS,
};
use crate::battle::data::client_17_456;
use crate::battle::data::failure::Built;
use crate::battle::data::row_reader::{
    action_name, action_name_of, inline_action_name, sets, with_unread,
};
use crate::battle::unit::unit_data::UnitData;
use crate::pathfinding::target::targeting_config::TargetingConfig;

/// The built unit's final unmodelled columns: 17.456's modelled exceptions dropped, then every
/// column the loader never read appended.
pub(super) fn settle_unmodelled(tables: &GameTables, row: &GameRow, data: &mut UnitData) {
    let client_17_456 = client_17_456::plays(tables.version());
    if client_17_456 {
        data.unmodelled_columns.retain(|c| c != "OnAfterDashAction" && c != "OnDamageTakenActionInstigatorAsSelf");
        // libg's pre-tick (0x12bc304) folds the row's tags into the word the push pass reads, as a buff's.
        let tags = row.string("GameTagsToSet").unwrap_or_default();
        if !unmodelled_tag(&tags.replace("NO_PUSHED_BY_ENEMY", "")) {
            data.unmodelled_columns.retain(|c| c != "GameTagsToSet");
        }
    }
    data.unmodelled_columns = with_unread(
        std::mem::take(&mut data.unmodelled_columns),
        row,
        PRESENTATION_UNIT_COLUMNS,
        INERT_UNIT_COLUMNS,
        PENDING_UNIT_COLUMNS,
    );
    // libg 0x12fc7ec draws rand(0) with no death spawn, and LogicRandom_rand n<1 draws nothing.
    let spawns = data.death_spawn_character.is_some() || data.death_spawn_character2.is_some();
    if client_17_456 && !spawns {
        data.unmodelled_columns.retain(|c| c != "RandomizeDeathSpawn");
    }
}

/// `String.isBlank`: every char is `Character.isWhitespace`.
fn is_blank(s: &str) -> bool {
    s.chars().all(|c| {
        matches!(
            c,
            '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | '\u{1c}'..='\u{1f}'
        ) || c.is_whitespace() && !matches!(c, '\u{a0}' | '\u{2007}' | '\u{202f}' | '\u{85}')
    })
}

/// Whether a comma list of tags names one that is not among the modelled row tags.
pub(super) fn unmodelled_tag(tags: &str) -> bool {
    tags.split(',')
        .any(|tag| !is_blank(tag) && !MODELLED_ROW_TAGS.contains(&trim(tag)))
}

/// The columns with OnStartChargingAction added when it names an action of a class whose run is
/// not established.
pub(super) fn with_charge_action(
    tables: &GameTables,
    columns: Vec<String>,
    row: &GameRow,
) -> Built<Vec<String>> {
    if !sets(row, "OnStartChargingAction")
        || runs_class(
            tables,
            CHARGE_ACTION_CLASSES,
            CHARGE_ACTION_CLASSES_17456,
            &row.string("OnStartChargingAction")?,
        )?
    {
        return Ok(columns);
    }
    let mut out = columns;
    out.push("OnStartChargingAction".to_owned());
    Ok(out)
}

/// The columns with OnAttackAction added when it names an action of a class whose run is not
/// established; an attack sequence entry's CustomOnAttackAction of another class adds
/// AttackSequenceList.
pub(super) fn with_attack_action(
    tables: &GameTables,
    columns: Vec<String>,
    row: &GameRow,
) -> Built<Vec<String>> {
    let mut out = columns;
    let action = if client_17_456::plays(tables.version()) {
        inline_action_name(tables, row, "OnAttackAction")?
    } else {
        action_name(row, "OnAttackAction")?
    };
    if let Some(action) = action
        && !runs_class(tables, ATTACK_ACTION_CLASSES, ATTACK_ACTION_CLASSES_17456, &action)?
    {
        out.push("OnAttackAction".to_owned());
    }
    if let Some(entries) = row.value("AttackSequenceList")
        && entries.is_array()
        && !out.iter().any(|c| c == "AttackSequenceList")
    {
        for entry in entries.elements() {
            let custom = action_name_of(
                row.name(),
                "CustomOnAttackAction",
                Some(entry.path("CustomOnAttackAction")),
            )?;
            if let Some(custom) = custom
                && !runs_class(tables, ATTACK_ACTION_CLASSES, ATTACK_ACTION_CLASSES_17456, &custom)?
            {
                out.push("AttackSequenceList".to_owned());
                break;
            }
        }
    }
    Ok(out)
}

/// Whether an action's class is among a hook's established ones (`later` from 17.456 on).
fn runs_class(tables: &GameTables, classes: &[&str], later: &[&str], action: &str) -> Built<bool> {
    let class = tables.action(action)?.class_type.as_str();
    Ok(classes.contains(&class)
        || client_17_456::plays(tables.version()) && later.contains(&class))
}

pub(super) fn unmodelled_columns(row: &GameRow) -> Built<Vec<String>> {
    let mut columns = Vec::new();
    for column in UNMODELLED_UNIT_COLUMNS {
        if sets(row, column) {
            columns.push((*column).to_owned());
        }
    }
    if sets(row, "Pushback") && !row.bool("TargetOnlyBuildings")? {
        columns.push("Pushback".to_owned());
    }
    // Only a hit-taken action run with the unit as its instigator is held.
    let instigator_as_self = row.bool("OnDamageTakenActionInstigatorAsSelf")?;
    if sets(row, "OnDamageTakenAction") && !instigator_as_self {
        columns.push("OnDamageTakenActionInstigatorAsSelf".to_owned());
    }
    // The special attack is modelled only as a troop's ring firing its special projectile.
    let ring = sets(row, "SpecialRange");
    let special = sets(row, "ProjectileSpecial");
    if ring && (!special || row.bool("IsBuilding")?) {
        columns.push("SpecialRange".to_owned());
    }
    if !row.string("SpawnCharacter")?.is_empty() {
        for column in UNMODELLED_SPAWNER_COLUMNS {
            if sets(row, column) {
                columns.push((*column).to_owned());
            }
        }
        if row.int_value("SpawnNumber")? == 0 && row.int_value("SpawnInterval")? == 0 {
            columns.push("SpawnCharacter".to_owned());
        }
        if sets(row, "SpawnCharacter3") && !sets(row, "SpawnCharacter2") {
            columns.push("SpawnCharacter3".to_owned());
        }
    } else {
        for column in ["SpawnCharacter2", "SpawnCharacter3"] {
            if sets(row, column) {
                columns.push(column.to_owned());
            }
        }
    }
    if unmodelled_tag(&row.string("GameTagsToSet")?) {
        columns.push("GameTagsToSet".to_owned());
    }
    if let Some(entries) = row.value("AttackSequenceList")
        && entries.is_array()
        && entries
            .elements()
            .any(|e| e.is_object() && unread_entry_field(e))
    {
        columns.push("AttackSequenceList".to_owned());
    }
    Ok(columns)
}

/// Whether an attack sequence entry sets a field that is neither read nor presentation.
fn unread_entry_field(entry: JNode<'_>) -> bool {
    entry.field_names().any(|field| {
        !SEQUENCE_ENTRY_FIELDS.contains(&field)
            && !PRESENTATION_SEQUENCE_ENTRY_FIELDS.contains(&field)
    })
}

/// A column the row's loader skips: marked as seen, and 0.
pub(super) fn not_loaded(row: &GameRow, column: &str) -> i32 {
    row.has(column);
    0
}

/// The columns of a row's death that are not modelled, those of its death spawn only with one.
pub(super) fn unmodelled_death_columns(row: &GameRow, spawns: bool) -> Built<Vec<String>> {
    let mut columns = Vec::new();
    for column in UNMODELLED_DEATH_COLUMNS {
        if sets(row, column) {
            columns.push((*column).to_owned());
        }
    }
    if spawns {
        for column in UNMODELLED_DEATH_SPAWN_COLUMNS {
            if sets(row, column) {
                columns.push((*column).to_owned());
            }
        }
    }
    if sets(row, "DeathSpawnCharacter2")
        && (!spawns
            || row.bool("DeathSpawnPushback")?
            || row.bool("SpawnConstPriority")?
            || sets(row, "DeathSpawnMinRadius"))
    {
        columns.push("DeathSpawnCharacter2".to_owned());
    }
    Ok(columns)
}

/// The loader's sight clip after its post-load pass: 1000 for a row that leaves it 0, and 0 for
/// a building.
pub(super) fn sight_clip(row: &GameRow) -> Built<i32> {
    if row.bool("IsBuilding")? {
        return Ok(0);
    }
    let clip = row.int_value("SightClip")?;
    Ok(if clip == 0 { TargetingConfig::STANDARD_SIGHT_CLIP } else { clip })
}
