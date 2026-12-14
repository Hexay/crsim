//! 17.456: ActionMorph turns its holder into a new object of MorphData (libg execute 0x11ad0f0,
//! Character_morph 0x12a6df8).

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::data::client_17_456;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_spawns;
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "Morph", rename_all = "camelCase")]
pub struct Morph {
    pub row: ActionRow,
    pub morph_data: String,
}

impl Morph {
    pub fn new(row: ActionRow, morph_data: String) -> Self {
        Morph { row, morph_data }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        _me: ActionRef,
        holder: EntityRef,
        _instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let owner = action_holder::owner(w, holder)?;
        // 17.456: 0x11ad0f0 and Character_morph never read the morphed flag, so a second ActionMorph in the tick
        // morphs again (native Q016132).
        let again = client_17_456::plays(w.records().tables().version());
        if w.as_ch(owner).is_some_and(|c| again || !c.morphed) {
            character_spawns::action_morph(w, owner, &self.morph_data);
        }
        None
    }
}
