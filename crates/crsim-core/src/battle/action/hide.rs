//! An action whose run sets the hidden tag for its duration, or until its hider leaves.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder;
use crate::battle::action::action_instance::{self as instance, ActionInstance};
use crate::battle::action::action_owner;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::action_run::Run;
use crate::battle::action::battle_action::{Action, ActionTree};
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

const STEP_MS: i32 = 50;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "Hide", rename_all = "camelCase")]
pub struct Hide {
    pub duration_ms: i32,
    pub stop_when_hider_dies: bool,
    pub hidden_tag: i64,
    pub row: ActionRow,
}

impl Hide {
    pub fn new(row: ActionRow, duration_ms: i32, stop_when_hider_dies: bool, hidden_tag: i64) -> Self {
        Hide {
            duration_ms,
            stop_when_hider_dies,
            hidden_tag,
            row,
        }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        _holder: EntityRef,
        instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let Some(instigator) = instigator else {
            crate::refuse!("{} runs with no cause, not modelled", self.row.name)
        };
        let owner = action_holder::owner(w, instigator).expect("a Hide's instigator has an owner");
        let hider_id = action_owner::action_id(w, owner);
        let run = Run::HideRun(Box::new(HideRun::new(hider_id)));
        Some(ActionInstance::new(w, me, run))
    }
}

/// `Hide.Run`.
#[derive(Clone, Debug, Default)]
pub struct HideRun {
    pub hider_id: i32,
    pub time_ms: i32,
}

impl HideRun {
    pub fn new(hider_id: i32) -> Self {
        HideRun { hider_id, time_ms: 0 }
    }

    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let me = instance::action(w, holder, serial);
        let tree = w.tree(me.tree);
        let a = row(&tree, me);
        instance::add_tags(w, holder, serial, a.hidden_tag);
        if a.duration_ms >= 1 && self.time_ms >= a.duration_ms {
            instance::finish(w, holder, serial);
            return;
        }
        self.time_ms += STEP_MS;
    }

    pub fn object_left(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32, left_id: i32) {
        let me = instance::action(w, holder, serial);
        if row(&w.tree(me.tree), me).stop_when_hider_dies && left_id == self.hider_id {
            instance::finish(w, holder, serial);
        }
    }
}

fn row(tree: &ActionTree, me: ActionRef) -> &Hide {
    let Action::Hide(a) = tree.get(me.id) else {
        unreachable!("a Hide run's action is a Hide")
    };
    a
}
