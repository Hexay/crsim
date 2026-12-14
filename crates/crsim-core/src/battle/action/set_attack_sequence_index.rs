//! An action that sets its owner's attack sequence index.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_owner;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "SetAttackSequenceIndex",
    rename_all = "camelCase"
)]
pub struct SetAttackSequenceIndex {
    pub row: ActionRow,
    pub index: i32,
    pub even_if_combat_disabled: bool,
    pub reset_hit_in_progress: bool,
}

impl SetAttackSequenceIndex {
    pub fn new(
        row: ActionRow,
        index: i32,
        even_if_combat_disabled: bool,
        reset_hit_in_progress: bool,
    ) -> Self {
        SetAttackSequenceIndex {
            row,
            index,
            even_if_combat_disabled,
            reset_hit_in_progress,
        }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        _me: ActionRef,
        holder: EntityRef,
        _instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let owner =
            action_holder::owner(w, holder).expect("SetAttackSequenceIndex runs on an owner");
        action_owner::set_attack_sequence_index(w, owner, self.index, self.even_if_combat_disabled);
        if self.reset_hit_in_progress {
            action_owner::reset_hit_in_progress(w, owner, self.even_if_combat_disabled);
        }
        None
    }
}
