//! What every reader of the battle's records shares: the row-reading helpers. Readers hold no
//! shared base; the helpers that need the tables take them.

use crsim_tables::JNode;
use crsim_tables::battle::data::game_row::GameRow;
use crsim_tables::battle::data::game_tables::GameTables;

use super::failure::{Built, Failure, check_argument};
use crate::pathfinding::combat::rarity_table::RarityTable;

pub const PROJECTILES: &str = "projectiles";
pub const GAME_TAGS: &str = "game_tags";

/// True when a row sets a column: a value that is not empty, false, 0 or an empty list.
pub fn set(row: &GameRow, column: &str) -> bool {
    sets(row, column)
}

/// True when a row sets a column: a value other than empty, 0 or false; a table unless empty.
pub fn sets(row: &GameRow, column: &str) -> bool {
    let Some(value) = row.value(column) else {
        return false;
    };
    if value.is_null() {
        return false;
    }
    if value.is_textual() {
        return !value.as_text().is_empty();
    }
    if value.is_boolean() {
        return value.as_boolean();
    }
    if value.is_number() {
        return value.as_double() != 0.0;
    }
    !value.is_empty()
}

/// The action row a hook column names, as a reference or by its name; None for none.
pub fn action_name(row: &GameRow, column: &str) -> Built<Option<String>> {
    action_name_of(row.name(), column, row.value(column))
}

/// The action row a column's value names; a value written as an inline row of its own is refused.
pub fn action_name_of(owner: &str, column: &str, value: Option<JNode<'_>>) -> Built<Option<String>> {
    let Some(value) = value.filter(|v| !v.is_null() && !v.is_missing_node()) else {
        return Ok(None);
    };
    if value.is_object() && !value.has("action") {
        return Err(Failure::unsupported(format!(
            "{owner} writes its {column} inline, as {}, which is not modelled",
            value.path("ClassType").as_text_or("an unnamed row")
        )));
    }
    let name = if value.is_object() {
        value.path("action").as_text_or("")
    } else {
        value.as_text()
    };
    Ok((!name.is_empty()).then_some(name))
}

/// The action row a column names, or, for a row written inline, the actions table's row named
/// after the row and the column; None for none.
pub fn inline_action_name(
    tables: &GameTables,
    row: &GameRow,
    column: &str,
) -> Built<Option<String>> {
    let Some(value) = row.value(column).filter(|v| !v.is_null()) else {
        return Ok(None);
    };
    if value.is_object() && !value.has("action") {
        let inline = format!("{}_{}", row.name(), column);
        check_argument(tables.action(&inline).is_ok(), || {
            format!("{} writes its {column} inline, with no row {inline}", row.name())
        })?;
        return Ok(Some(inline));
    }
    let name = if value.is_object() {
        value.path("action").as_text_or("")
    } else {
        value.as_text()
    };
    Ok((!name.is_empty()).then_some(name))
}

/// Whether a column's value names an action row, by reference or by name, rather than inline.
pub fn named_action(value: Option<JNode<'_>>) -> bool {
    let Some(value) = value.filter(|v| !v.is_null() && !v.is_missing_node()) else {
        return false;
    };
    value.is_textual() || value.is_object() && value.has("action")
}

/// Whether every element of a group's sub-actions names an action row, none written inline.
pub fn names_only(sub_actions: JNode<'_>) -> bool {
    if !sub_actions.is_array() || sub_actions.is_empty() {
        return false;
    }
    sub_actions.elements().all(|sub| {
        sub.is_textual() || sub.is_object() && sub.size() == 1 && sub.path("action").is_textual()
    })
}

/// Whether a column holds an inline group of named rows that the actions table has a row for.
pub fn inline_named_group(tables: &GameTables, row: &GameRow, column: &str) -> bool {
    row.value(column).is_some_and(|value| {
        value.is_object()
            && !value.has("action")
            && value.path("ClassType").as_text() == "ActionGroup"
            && names_only(value.path("SubActions"))
            && tables.action(&format!("{}_{}", row.name(), column)).is_ok()
    })
}

pub fn tag_bits(tables: &GameTables, names: &str) -> Built<i64> {
    let mut bits = 0i64;
    for name in names.split(',') {
        let tag = crsim_tables::num_parse::trim(name);
        if tag.is_empty() {
            continue;
        }
        let tags = tables.table(GAME_TAGS)?;
        check_argument(tags.has(tag), || format!("the game tables have no game tag {tag}"))?;
        bits |= 1i64.wrapping_shl(tags.row(tag)?.index() as u32);
    }
    Ok(bits)
}

/// The published rarity row of that name; a row without a rarity is scaled as Common.
pub fn rarity(name: &str) -> Built<RarityTable> {
    if name.is_empty() {
        return Ok(RarityTable::COMMON);
    }
    RarityTable::PUBLISHED
        .iter()
        .find(|r| r.name == name)
        .cloned()
        .ok_or_else(|| Failure::argument(format!("no published rarity {name}")))
}

/// An array column of whole numbers; an empty list for a column left out.
pub fn ints(row: &GameRow, column: &str) -> Built<Vec<i32>> {
    let mut out = Vec::new();
    for element in array_of(row, column)? {
        out.push(row.int_element(column, element)?);
    }
    Ok(out)
}

/// An array column's elements; none for a column left out or an empty cell. A column of one
/// value of another shape is refused.
pub fn array_of<'a>(row: &'a GameRow, column: &str) -> Built<Vec<JNode<'a>>> {
    let value = row.value(column);
    match value {
        Some(v) if v.is_array() => Ok(v.elements().collect()),
        Some(v) if !(v.is_textual() && v.as_text().is_empty()) => {
            row.strings(column)?;
            Ok(Vec::new())
        }
        _ => Ok(Vec::new()),
    }
}

/// The unmodelled columns a row already lists, followed by every other column it sets that its
/// loader never read and that is neither presentation, inert nor pending, in name order.
pub fn with_unread(
    listed: Vec<String>,
    row: &GameRow,
    presentation: &[&str],
    inert: &[&str],
    pending: &[&str],
) -> Vec<String> {
    let mut unread = Vec::new();
    // One copy of the read set. `sets` marks only the column it tests, already past its own test.
    let read = row.read();
    for column in row.columns().keys() {
        let c = column.as_str();
        if !read.contains(c)
            && !listed.iter().any(|l| l == c)
            && !presentation.contains(&c)
            && !inert.contains(&c)
            && !pending.contains(&c)
            && sets(row, c)
        {
            unread.push(column.clone());
        }
    }
    if unread.is_empty() {
        return listed;
    }
    unread.sort();
    let mut all = listed;
    all.extend(unread);
    all
}

/// A column of row names, written as one name or a list of them.
pub fn names_of(row: &GameRow, column: &str) -> Built<Vec<String>> {
    if row.has(column) && row.value(column).is_some_and(|v| v.is_textual()) {
        let name = row.string(column)?;
        return Ok(if name.is_empty() { Vec::new() } else { vec![name] });
    }
    Ok(row.strings(column)?)
}

/// A column of numbers, written as one number or a list of them; empty when the row sets none.
pub fn ints_of(row: &GameRow, column: &str) -> Built<Vec<i32>> {
    let Some(value) = row.value(column) else {
        return Ok(Vec::new());
    };
    if !value.is_array() {
        return Ok(vec![row.int_value(column)?]);
    }
    Ok(row.ints(column)?)
}
