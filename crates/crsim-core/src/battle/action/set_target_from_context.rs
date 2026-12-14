//! 17.456 ActionSetTargetFromContext (data load 0x11bf500, execute 0x11bf428): the object whose global id
//! the context's board holds under Key becomes the owner's targeting reference at once, through
//! Targeting_setReference(comp, obj, force 0, 0, AllowInvalidTarget).

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::battle::unit::character_entity::{self, TARGETING_SLOT};
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "SetTargetFromContext", rename_all = "camelCase")]
pub struct SetTargetFromContext {
    pub row: ActionRow,
    pub from_scratch: bool,
    pub key: i32,
    pub even_with_combat_component_disabled: bool,
    pub allow_invalid_target: bool,
}

impl SetTargetFromContext {
    pub fn start(
        &self,
        w: &mut BattleWorld,
        _me: ActionRef,
        holder: EntityRef,
        _instigator: Option<EntityRef>,
        context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let context = context?;
        let id = w.context(context).read_board(self.from_scratch, self.key).unwrap_or(-1);
        if id == -1 {
            return None;
        }
        let owner = action_holder::owner(w, holder)?;
        match w.slot(owner) {
            Slot::Character(_) => {}
            // Componentless in libg (only Character_setLevel adds components): no comp[0] to set.
            Slot::Projectile(_) | Slot::AreaEffect(_) => return None,
            Slot::Tower(_) | Slot::ActionOwner(_) => crate::refuse!(
                "{} sets the target of a tower or an action owner, which is not modelled",
                self.row.name
            ),
        }
        if !self.even_with_combat_component_disabled && !w.ch(owner).entity.base.is_active(TARGETING_SLOT) {
            return None;
        }
        let target = w.live_object(id)?;
        character_entity::selection_set_reference(w, owner, Some(target), false, false, self.allow_invalid_target);
        None
    }
}
