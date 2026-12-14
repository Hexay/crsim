//! An action whose run changes nothing the simulation reads; a lasting one keeps a run that never
//! finishes by itself.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::action_run::Run;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "InertAction", rename_all = "camelCase")]
pub struct InertAction {
    pub lasting: bool,
    pub row: ActionRow,
}

impl InertAction {
    /// A row with no run.
    pub fn new(row: ActionRow) -> Self {
        InertAction::with_lasting(row, false)
    }

    pub fn with_lasting(row: ActionRow, lasting: bool) -> Self {
        InertAction { lasting, row }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        _holder: EntityRef,
        _instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        if !self.lasting {
            return None;
        }
        Some(ActionInstance::new(
            w,
            me,
            Run::InertActionRun(Box::new(InertActionRun)),
        ))
    }
}

/// The anonymous run of a lasting InertAction: never finishes by itself.
#[derive(Clone, Debug, Default)]
pub struct InertActionRun;

impl InertActionRun {
    pub fn update(&mut self, _w: &mut BattleWorld, _holder: EntityRef, _serial: u32) {}
}
