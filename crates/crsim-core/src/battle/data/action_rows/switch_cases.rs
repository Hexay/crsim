//! ActionRows: the inline cases of the switch, ActionGroup through ActionSetAttackSequenceIndex
//! split by what the actions do: `context` (groups, branches, context
//! and durations), `abilities` (card, champion, group and quest rows), `effects` (intervals and
//! the owner effects).

mod abilities;
mod context;
mod effects;

/// The list without gaps: panics on a missing element, which the data never holds.
fn copy_of<T>(list: Vec<Option<T>>) -> Vec<T> {
    list.into_iter()
        .map(|e| e.expect("List.copyOf: a null element"))
        .collect()
}
