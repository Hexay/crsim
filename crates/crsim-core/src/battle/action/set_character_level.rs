//! A level change on the cause (or, with ExecuteOnParent, the holder's owner): a relative or
//! absolute number, or an expression for the relative adjustment.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_owner;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::functions::IntSupplier;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

const STEPS_MASK: i32 = 0xff;
const MAX_STEPS: i32 = 99;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "SetCharacterLevel", rename_all = "camelCase")]
pub struct SetCharacterLevel {
    pub row: ActionRow,
    pub relative_adjustment: i32,
    pub absolute_level: i32,
    pub relative_expression: Option<IntSupplier>,
    pub on_parent: bool,
}

impl SetCharacterLevel {
    pub fn new(
        row: ActionRow,
        relative_adjustment: i32,
        absolute_level: i32,
        on_parent: bool,
    ) -> Self {
        SetCharacterLevel {
            row,
            relative_adjustment,
            absolute_level,
            relative_expression: None,
            on_parent,
        }
    }

    pub fn of_expression(
        row: ActionRow,
        relative_expression: IntSupplier,
        on_parent: bool,
    ) -> Self {
        SetCharacterLevel {
            row,
            relative_adjustment: 0,
            absolute_level: 0,
            relative_expression: Some(relative_expression),
            on_parent,
        }
    }

    /// (start(holder) :121 passes no cause)
    pub fn start(
        &self,
        w: &mut BattleWorld,
        _me: ActionRef,
        holder: EntityRef,
        instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let cause = if self.on_parent {
            action_holder::owner(w, holder)
        } else {
            instigator.and_then(|i| action_holder::owner(w, i))
        };
        let cause = cause.filter(|&c| action_owner::action_alive(w, c))?;
        if let Some(relative) = &self.relative_expression {
            if !action_owner::action_character(w, cause) {
                return None;
            }
            let current = action_owner::action_packed_level(w, cause);
            let steps = (current as i8 as i32)
                .wrapping_add(relative.get_as_int(w))
                .clamp(0, MAX_STEPS);
            action_owner::change_level(w, cause, (current & !STEPS_MASK) | steps);
            return None;
        }
        let current = action_owner::action_packed_level(w, cause);
        let steps = if self.relative_adjustment != 0 {
            current.wrapping_add(self.relative_adjustment) & STEPS_MASK
        } else {
            self.absolute_level.wrapping_add(!(current >> 8)) & STEPS_MASK
        };
        action_owner::change_level(w, cause, (current & !STEPS_MASK) | steps);
        None
    }
}
