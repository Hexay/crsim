//! An action that schedules its parts the moment it is scheduled, each at the group's delay plus its
//! own entry of the delay list; its context mode decides the context the parts carry.

use serde::Serialize;

use crate::battle::action::action_holder;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;
use crate::battle::action::battle_action::ActionId;

/// What the group hands its parts as their context.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ContextMode {
    /// No context, whatever the group was scheduled with.
    None,
    /// A context made for each schedule of the group.
    Create,
    /// The context the group was scheduled with, or one made for it when it came with none.
    Inherit,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "Group", rename_all = "camelCase")]
pub struct Group {
    pub row: ActionRow,
    pub parts: Vec<ActionId>,
    pub part_delays_ms: Vec<i32>,
    pub context_mode: ContextMode,
}

impl Group {
    pub fn new(
        row: ActionRow,
        parts: Vec<ActionId>,
        part_delays_ms: Vec<i32>,
        context_mode: ContextMode,
    ) -> Self {
        Group {
            row,
            parts,
            part_delays_ms,
            context_mode,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn scheduled(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        holder: EntityRef,
        delay_ms: i32,
        immediate: bool,
        instigator: Option<EntityRef>,
        context: Option<ContextRef>,
    ) {
        // The start gate is asked with the context the group was scheduled with.
        if let Some(gate) = &self.row.execute_if
            && gate.get_as_int(w) == 0
        {
            return;
        }
        let handed = match self.context_mode {
            ContextMode::None => None,
            ContextMode::Create => Some(w.new_context()),
            ContextMode::Inherit => Some(context.unwrap_or_else(|| w.new_context())),
        };
        for (i, part) in self.parts.iter().enumerate() {
            let own = self.part_delays_ms.get(i).copied().unwrap_or(0);
            action_holder::schedule_with_context(
                w,
                holder,
                me.sibling(*part),
                delay_ms + own,
                immediate,
                instigator,
                handed,
            );
        }
    }

    pub fn start(
        &self,
        _w: &mut BattleWorld,
        _me: ActionRef,
        _holder: EntityRef,
        _instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        None
    }
}

/// `ActionRows.contextMode`: a ContextMode column's mode, none for any other text.
pub fn context_mode(text: &str) -> ContextMode {
    match text {
        "Create" => ContextMode::Create,
        "Inherit" => ContextMode::Inherit,
        _ => ContextMode::None,
    }
}
