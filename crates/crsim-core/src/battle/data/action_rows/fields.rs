//! ActionRows' static field readers, the effect flags, the update phase and MistypedField.
//! `f` is a row's `fields()`; `f.get` answers None for a missing field.

use crsim_tables::JNode;
use crsim_tables::battle::data::game_action::GameAction;
use crsim_tables::battle::data::game_row::{is_whole, shape};

use crate::battle::action::battle_action::ANY_PHASE;
use crate::battle::data::failure::{Built, Failure};

/// `EntityActions.PHASE_POST_GAME_OBJECT_TICK`.
pub const PHASE_POST_GAME_OBJECT_TICK: i32 = 3;

const LOOPING: &str = "looping";
const LINK_LIFE: &str = "linklifetoactionlife";

/// `new MistypedField(column, value, expected)`.
pub fn mistyped(column: &str, value: JNode<'_>, expected: &str) -> Failure {
    mistyped_what(&format!(
        "sets {column} to {} where {expected} is read",
        shape(value)
    ))
}

/// `new MistypedField(what)`: said without the row's name, which the build adds.
pub fn mistyped_what(what: &str) -> Failure {
    Failure::Mistyped(format!("{what}, which is not modelled"))
}

/// A field read as unset: absent, null, or an empty text.
fn unset(value: Option<JNode<'_>>) -> Option<JNode<'_>> {
    value.filter(|v| !v.is_null() && !(v.is_textual() && v.as_text().is_empty()))
}

pub fn integer(f: JNode<'_>, column: &str) -> Built<i32> {
    integer_or(f, column, 0)
}

pub fn integer_or(f: JNode<'_>, column: &str, fallback: i32) -> Built<i32> {
    let Some(value) = unset(f.get(column)) else {
        return Ok(fallback);
    };
    if !is_whole(value) {
        return Err(mistyped(column, value, "a number"));
    }
    Ok(value.as_int())
}

pub fn bool(f: JNode<'_>, column: &str) -> Built<bool> {
    bool_or(f, column, false)
}

pub fn bool_or(f: JNode<'_>, column: &str, fallback: bool) -> Built<bool> {
    let Some(value) = unset(f.get(column)) else {
        return Ok(fallback);
    };
    if !value.is_boolean() {
        return Err(mistyped(column, value, "a boolean"));
    }
    Ok(value.as_boolean())
}

/// A field as a string: the fallback when the row leaves it out (an empty text is itself).
pub fn text(f: JNode<'_>, column: &str, fallback: &str) -> Built<String> {
    let Some(value) = f.get(column).filter(|v| !v.is_null()) else {
        return Ok(fallback.to_owned());
    };
    if !value.is_textual() {
        return Err(mistyped(column, value, "a text"));
    }
    Ok(value.as_text())
}

/// A field of whole numbers, written as a list of them or as one.
pub fn ints(f: JNode<'_>, column: &str) -> Built<Vec<i32>> {
    let mut out = Vec::new();
    match f.get(column) {
        Some(values) if values.is_array() => {
            for value in values.elements() {
                if !is_whole(value) {
                    return Err(mistyped(column, value, "a list of numbers"));
                }
                out.push(value.as_int());
            }
        }
        Some(values) if !values.is_null() => {
            let value = integer(f, column)?;
            if !(values.is_textual() && values.as_text().is_empty()) {
                out.push(value);
            }
        }
        _ => {}
    }
    Ok(out)
}

/// `sets(f, column)`: set to anything but null, false, 0, an empty container or an empty text.
pub fn sets(f: JNode<'_>, column: &str) -> bool {
    f.get(column).is_some_and(|value| {
        !value.is_null()
            && !(value.is_boolean() && !value.as_boolean())
            && !(value.is_number() && value.as_int() == 0)
            && !(value.is_container_node() && value.is_empty())
            && !(value.is_textual() && value.as_text().is_empty())
    })
}

/// A column that names a row, as the name or a reference to it; None when unset or empty.
pub fn row_name(value: Option<JNode<'_>>) -> Option<String> {
    let value = value.filter(|v| !v.is_null())?;
    let name = if value.is_object() {
        value.path("action").as_text_or("")
    } else {
        value.as_text()
    };
    (!name.is_empty()).then_some(name)
}

/// A row's update phase: any phase when it sets none; PostGameObjectTick is the one name read.
pub fn update_phase(f: JNode<'_>) -> Built<i32> {
    let Some(value) = unset(f.get("UpdatePhase")) else {
        return Ok(ANY_PHASE);
    };
    if value.is_textual() && value.as_text() == "PostGameObjectTick" {
        return Ok(PHASE_POST_GAME_OBJECT_TICK);
    }
    Err(mistyped("UpdatePhase", value, "a phase name the battle reads"))
}

/// Whether an action row only plays an effect that ends as it plays.
pub fn inert_effect(row: &GameAction) -> Built<bool> {
    Ok(row.class_type == "ActionPlayEffect" && !lasting(&row.name, row.fields().get("EffectFlags"))?)
}

/// True when an effect row's flags keep a run: Looping or LinkLifeToActionLife among them.
pub fn lasting(row: &str, flags: Option<JNode<'_>>) -> Built<bool> {
    let Some(flags) = flags.filter(|v| !v.is_null()) else {
        return Ok(false);
    };
    let text = if flags.is_array() {
        if flags.size() != 1 {
            return Err(Failure::unsupported(format!(
                "{row} writes its effect flags as an array of {}, not modelled",
                flags.size()
            )));
        }
        flags.path_index(0).as_text()
    } else {
        flags.as_text()
    };
    Ok(text.split(',').any(|flag| {
        // Locale.ROOT lowercase: the flags are ASCII.
        let name = crsim_tables::num_parse::trim(flag).to_lowercase();
        name == LOOPING || name == LINK_LIFE
    }))
}
