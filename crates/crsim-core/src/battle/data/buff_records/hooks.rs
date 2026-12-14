//! BuffRecords' column tests: the inert damage reduction action, the hook actions and the tags.

use crsim_tables::battle::data::game_row::GameRow;
use crsim_tables::battle::data::game_tables::GameTables;
use crsim_tables::num_parse::trim;

use super::{MODELLED_BUFF_TAGS, MODELLED_BUFF_TAGS_17456};
use crate::battle::data::action_rows::inert_effect;
use crate::battle::data::client_17_456;
use crate::battle::data::failure::Built;
use crate::battle::data::row_reader::{
    action_name, inline_action_name, inline_named_group, named_action,
};

/// Whether a buff column is OnDamageReductionAction and that action only plays an effect for as
/// long as it plays, so scheduling it changes nothing.
pub(super) fn inert_damage_reduction_action(
    tables: &GameTables,
    row: &GameRow,
    column: &str,
) -> Built<bool> {
    Ok(column == "OnDamageReductionAction" && inert_effect(tables.action(&row.string(column)?)?)?)
}

/// A buff's start, remove or stacked action: the row the column names, or the row of an inline
/// group of named rows; None for none and any other one written inline.
pub(super) fn hook_action(
    tables: &GameTables,
    row: &GameRow,
    column: &str,
) -> Built<Option<String>> {
    if inline_named_group(tables, row, column) {
        return inline_action_name(tables, row, column);
    }
    if named_action(row.value(column)) {
        action_name(row, column)
    } else {
        Ok(None)
    }
}

/// Whether the battle reads a buff's hook action: one that names a row, or a group of named rows
/// written inline.
pub(super) fn read_hook(tables: &GameTables, row: &GameRow, column: &str) -> bool {
    named_action(row.value(column)) || inline_named_group(tables, row, column)
}

/// Whether a buff column is its tags and every tag it sets is one the battle reads.
pub(super) fn modelled_buff_tags(tables: &GameTables, row: &GameRow, column: &str) -> Built<bool> {
    if column != "GameTagsToSet" {
        return Ok(false);
    }
    let later = client_17_456::plays(tables.version());
    for tag in row.string(column)?.split(',') {
        let tag = trim(tag);
        if !is_blank(tag)
            && !MODELLED_BUFF_TAGS.contains(&tag)
            && !(later && MODELLED_BUFF_TAGS_17456.contains(&tag))
        {
            return Ok(false);
        }
    }
    Ok(true)
}

pub(super) fn is_blank(s: &str) -> bool {
    s.chars().all(char::is_whitespace)
}
