//! An action's identity at run time. A built tree is adopted into `w.trees` once
//! (`BattleWorld::adopt`), and an action is its tree's id with its place in that tree; two
//! actions are the same action exactly when these are equal.

use super::battle_action::ActionId;

/// A tree's place in `BattleWorld.trees`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TreeId(pub u32);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ActionRef {
    pub tree: TreeId,
    pub id: ActionId,
}

impl ActionRef {
    pub fn new(tree: TreeId, id: ActionId) -> Self {
        ActionRef { tree, id }
    }

    /// Another action of the same tree, as a row names its next action or its parts.
    pub fn sibling(self, id: ActionId) -> Self {
        ActionRef { tree: self.tree, id }
    }
}
