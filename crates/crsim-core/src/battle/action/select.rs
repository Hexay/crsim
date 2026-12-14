//! An action that schedules one of its parts the moment it is scheduled: the first part whose
//! condition holds, else the part its condition's value names.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::battle_action::{ActionId, defaults};
use crate::battle::action::functions::IntSupplier;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "Select", rename_all = "camelCase")]
pub struct Select {
    pub row: ActionRow,
    pub parts: Vec<ActionId>,
    pub condition: Option<IntSupplier>,
    pub part_conditions: Option<Vec<IntSupplier>>,
    pub pass_delay: bool,
}

impl Select {
    pub fn new(
        row: ActionRow,
        parts: Vec<ActionId>,
        condition: Option<IntSupplier>,
        part_conditions: Option<Vec<IntSupplier>>,
        pass_delay: bool,
    ) -> Self {
        Select {
            row,
            parts,
            condition,
            part_conditions,
            pass_delay,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn scheduled(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        holder: EntityRef,
        delay_ms: i32,
        _immediate: bool,
        instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) {
        let tree = w.tree(me.tree);
        if let Some(execute_if) = defaults::execute_if(&tree, me.id)
            && execute_if.get_as_int(w) == 0
        {
            return;
        }
        if let Some(chosen) = self.choose(w, me) {
            let delay = if self.pass_delay { delay_ms } else { 0 };
            action_holder::schedule_caused(w, holder, chosen, delay, false, instigator);
        }
    }

    pub fn choose(&self, w: &mut BattleWorld, me: ActionRef) -> Option<ActionRef> {
        if self.parts.is_empty() {
            return None;
        }
        if let Some(part_conditions) = &self.part_conditions
            && !part_conditions.is_empty()
        {
            let mut i = 0;
            while i < part_conditions.len() && i < self.parts.len() {
                if part_conditions[i].get_as_int(w) != 0 {
                    return Some(me.sibling(self.parts[i]));
                }
                i += 1;
            }
            return if part_conditions.len() < self.parts.len() {
                Some(me.sibling(self.parts[part_conditions.len()]))
            } else {
                None
            };
        }
        let condition = self.condition.as_ref()?;
        let index = condition.get_as_int(w);
        if index < 0 {
            None
        } else {
            Some(me.sibling(self.parts[index as usize % self.parts.len()]))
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
