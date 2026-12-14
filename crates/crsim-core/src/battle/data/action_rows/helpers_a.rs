//! ActionRows: the class builders chainProjectileAttack through aliveTimer,
//! split into `attacks` (chain, net, friend collector, chef, hit buff), `pushes` (the carried push,
//! the push from its cause, the uppercut, the knock), `moves` (air/ground, reroll, relocation,
//! axe, rolling projectile, capture) and `spawns` (buff spawn, shape selector, barrage, bomb drop,
//! resetable area effect, alive timer).

mod attacks;
mod moves;
mod pushes;
mod spawns;

use crsim_tables::JNode;

use crate::battle::action::battle_action::ActionId;

/// `f.get(column).asText()`: panics when the row leaves the column out; no shipped row does.
fn present_text(f: JNode<'_>, column: &str) -> String {
    f.get(column)
        .unwrap_or_else(|| panic!("NullPointer: no {column} in the row"))
        .as_text()
}

/// A built list without gaps: panics on an element naming no action; no shipped row has one.
fn non_null(actions: Vec<Option<ActionId>>) -> Vec<ActionId> {
    actions
        .into_iter()
        .map(|a| a.expect("NullPointer: an action list holding null"))
        .collect()
}
