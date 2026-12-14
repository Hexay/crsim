//! The Goblin Cage's shake: a run that is listed and stepped doing nothing.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::action_run::Run;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "PlayAnimationIfHasTarget", rename_all = "camelCase")]
pub struct PlayAnimationIfHasTarget {
    pub row: ActionRow,
}

impl PlayAnimationIfHasTarget {
    pub fn new(row: ActionRow) -> Self {
        PlayAnimationIfHasTarget { row }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        _holder: EntityRef,
        _instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let run = Run::PlayAnimationIfHasTargetRun(Box::default());
        Some(ActionInstance::new(w, me, run))
    }
}

/// The anonymous ActionInstance of `start` :39.
#[derive(Clone, Debug, Default)]
pub struct PlayAnimationIfHasTargetRun;

impl PlayAnimationIfHasTargetRun {
    pub fn update(&mut self, _w: &mut BattleWorld, _holder: EntityRef, _serial: u32) {}
}
