//! 16.635: the refusal of a character spawn's ActionToRunOnSpawned whose subtree reads its
//! binding. The subtree runs on the spawned unit as a sibling of the spawner's tree, so its
//! expressions read the spawner; 17.456 rebuilds it on the child (`character_spawns::on_spawned_action`).

use std::collections::HashSet;

use crsim_tables::JNode;
use crsim_tables::battle::data::game_tables::GameTables;

use crate::battle::data::failure::{Built, Failure};

/// The columns the action builders compile as expressions.
const EXPRESSION_COLUMNS: &[&str] = &[
    "ActionPausedIfTrue",
    "AddedDamage",
    "BaseValue",
    "ChainCompleteIfTrue",
    "Condition",
    "ExecuteIfTrue",
    "ForceStopIfTrue",
    "PerActionConditions",
    "PinnedActiveExpression",
    "PinnedPositionXExpression",
    "PinnedPositionYExpression",
    "RelativeLevelAdjustmentExpression",
    "SpeedOverride",
    "TargetExprX",
    "TargetExprY",
    "UpgradeBarIfTrue",
    "Value",
    "XPositionExpression",
    "YPositionExpression",
];

/// Refuses `spawner` when a row under `root` holds an expression that reads its binding.
pub(super) fn refuse_binding_dependent(tables: &GameTables, spawner: &str, root: &str) -> Built<()> {
    let mut seen = HashSet::new();
    let mut stack = vec![root.to_owned()];
    while let Some(name) = stack.pop() {
        if !seen.insert(name.clone()) {
            continue;
        }
        let Ok(row) = tables.action(&name) else {
            continue;
        };
        for (column, value) in row.fields().fields() {
            if EXPRESSION_COLUMNS.contains(&column)
                && let Some(text) = texts(value).into_iter().find(|t| reads_binding(t))
            {
                return Err(Failure::unsupported(format!(
                    "{spawner} runs {root} on the spawned unit, and {name}.{column} \
                     ({text}) reads a binding whose owner is not established"
                )));
            }
            action_names(value, &mut stack);
        }
    }
    Ok(())
}

fn texts(value: JNode<'_>) -> Vec<String> {
    if value.is_array() {
        value.elements().filter(|e| e.is_textual()).map(|e| e.as_text()).collect()
    } else if value.is_textual() {
        vec![value.as_text()]
    } else {
        Vec::new()
    }
}

fn action_names(value: JNode<'_>, out: &mut Vec<String>) {
    if value.is_object() {
        if value.size() == 1
            && let Some(name) = value.get("action").filter(|n| n.is_textual())
        {
            out.push(name.as_text());
        }
        for (_, inner) in value.fields() {
            action_names(inner, out);
        }
    } else if value.is_array() {
        for inner in value.elements() {
            action_names(inner, out);
        }
    }
}

/// An identifier other than `as_int`, a `#` context key or a boolean literal reads the binding's
/// owner (its data, tags, variables, position or `self`).
fn reads_binding(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if c.is_ascii_alphabetic() || c == b'_' || c == b'#' {
            let start = i;
            i += 1;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let word = &text[start..i];
            if !word.starts_with('#') && !matches!(word, "as_int" | "true" | "false") {
                return true;
            }
        } else if c.is_ascii_digit() {
            while i < bytes.len() && bytes[i].is_ascii_alphanumeric() {
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::reads_binding;

    #[test]
    fn context_keys_and_literals_do_not_read_the_binding() {
        assert!(!reads_binding("as_int(#damage) * 2"));
        assert!(!reads_binding("true"));
        assert!(!reads_binding("100"));
        assert!(reads_binding("is_crown_tower"));
        assert!(reads_binding("!list_contains(#Zap_crazy1_context_list, self)"));
        assert!(reads_binding("Assassin_crazy_1_clone_already_dash > 0"));
    }
}
