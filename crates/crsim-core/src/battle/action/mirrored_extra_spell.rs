//! A mirrored extra spell: the projectile a spell's cast throws besides its own, turned over
//! across the arena's width.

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
#[serde(tag = "$class", rename = "MirroredExtraSpell", rename_all = "camelCase")]
pub struct MirroredExtraSpell {
    pub projectile: String,
    pub row: ActionRow,
}

impl MirroredExtraSpell {
    pub fn new(row: ActionRow, projectile: String) -> Self {
        MirroredExtraSpell { projectile, row }
    }

    /// (start(holder) :41 passes null).
    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        _holder: EntityRef,
        instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let cause = instigator.and_then(|i| action_holder::owner(w, i));
        let Some(cause) = cause else {
            crate::refuse!(
                "{} runs with no cause to mirror, which is not modelled",
                self.row.name
            );
        };
        action_owner::mirrored_extra_spell(w, cause, me);
        None
    }
}
