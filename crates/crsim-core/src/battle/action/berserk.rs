//! An action that resets the owner's attack sequence as it starts and steps it on each attack's end.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder::{self, holder_mut};
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_owner;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::action_run::Run;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Event {
    #[default]
    Start,
    Notice,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "Berserk", rename_all = "camelCase")]
pub struct Berserk {
    pub row: ActionRow,
}

impl Berserk {
    pub fn new(row: ActionRow) -> Self {
        Berserk { row }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        holder: EntityRef,
        _instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let buffed = holder_mut(w, holder)
            .running
            .iter()
            .any(|i| matches!(i.run, Run::GiantBufferBuffRun(_)));
        if buffed {
            crate::refuse!(
                "{} started beside an enchanting buff, which is not modelled",
                self.row.name
            );
        }
        let owner = action_holder::owner(w, holder).expect("a Berserk's holder has an owner");
        let before = action_owner::attack_sequence_index(w, owner);
        action_owner::set_attack_sequence_index(w, owner, 0, true);
        let index = action_owner::attack_sequence_index(w, owner);
        action_owner::berserked(w, owner, Event::Start, before, index);
        let run = Run::BerserkRun(Box::new(BerserkRun::new(owner)));
        Some(ActionInstance::new(w, me, run))
    }
}

#[derive(Clone, Debug, Default)]
pub struct BerserkRun {
    pub owner: EntityRef,
}

impl BerserkRun {
    pub fn new(owner: EntityRef) -> Self {
        BerserkRun { owner }
    }

    pub fn update(&mut self, _w: &mut BattleWorld, _holder: EntityRef, _serial: u32) {}

    pub fn attack_ended(&mut self, w: &mut BattleWorld, _holder: EntityRef, _serial: u32) {
        let before = action_owner::attack_sequence_index(w, self.owner);
        let next = if before > 0 { 0 } else { before + 1 };
        action_owner::set_attack_sequence_index(w, self.owner, next, true);
        let index = action_owner::attack_sequence_index(w, self.owner);
        action_owner::berserked(w, self.owner, Event::Notice, before, index);
    }
}
