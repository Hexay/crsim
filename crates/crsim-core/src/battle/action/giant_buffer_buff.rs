//! A hit-enchanting buff: a number of its target's hits deal added damage, scaled per unit or
//! projectile row. Split: giant_buffer_buff/run.rs holds the run.

mod run;

pub use run::GiantBufferBuffRun;

use std::collections::BTreeMap;

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder as ah;
use crate::battle::action::action_instance::{self as ai, ActionInstance};
use crate::battle::action::action_owner as ao;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::action_run::Run;
use crate::battle::action::battle_action::{Action, ActionId};
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

const RUNNING: i32 = 1;
const FINISHING: i32 = 2;

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "GiantBufferBuff$Columns",
    rename_all = "camelCase"
)]
pub struct Columns {
    pub attack_amount: i32,
    pub attack_amount_action: Option<ActionId>,
    pub on_finished_action: Option<ActionId>,
    pub added_damage: i32,
    pub added_crown_tower_damage: i32,
    pub finish_if_instigator_dies_ms: i32,
    pub instigator_depth: i32,
    // Immutable, read by key only.
    pub character_multipliers: BTreeMap<String, i32>,
    pub projectile_multipliers: BTreeMap<String, i32>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "GiantBufferBuff", rename_all = "camelCase")]
pub struct GiantBufferBuff {
    pub row: ActionRow,
    pub columns: Columns,
}

/// The columns of the GiantBufferBuff `action` names (a run reads its action's columns).
fn columns_of(w: &BattleWorld, action: ActionRef) -> Columns {
    let tree = w.tree(action.tree);
    match tree.get(tree.resolve(action.id)) {
        Action::GiantBufferBuff(a) => a.columns.clone(),
        _ => unreachable!("a GiantBufferBuff run on another action"),
    }
}

impl GiantBufferBuff {
    pub fn new(row: ActionRow, columns: Columns) -> Self {
        GiantBufferBuff { row, columns }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        holder: EntityRef,
        instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let owner = ah::owner(w, holder).expect("an owned holder");
        let mut run = GiantBufferBuffRun::new(owner);
        let finished = self.begin(w, me, &mut run, instigator);
        let mut made = ActionInstance::new(w, me, Run::GiantBufferBuffRun(Box::new(run)));
        if finished {
            made.finish();
        }
        Some(made)
    }

    /// True when the run should finish (the caller finishes the run's instance).
    pub fn begin(&self, w: &mut BattleWorld, me: ActionRef, run: &mut GiantBufferBuffRun, instigator: Option<EntityRef>) -> bool {
        let Some(mut found) = instigator.and_then(|i| ah::owner(w, i)) else {
            // A cause with no object ends the run at once, before any child is given a run.
            return true;
        };
        let mut depth = self.columns.instigator_depth;
        // A depth of 0 or below keeps the cause as the giver without its id.
        let keeps_source = depth >= 1;
        if keeps_source {
            while depth >= 2 {
                if ao::action_area_effect(w, found) {
                    // The game's next link from an area effect is its parent; the battle core keeps
                    // it only for an area effect an action's spawn made, so the walk is refused.
                    crate::refuse!(
                        "{} walks back from an area effect to its parent, which is not modelled",
                        self.row.name
                    );
                }
                if !ao::action_created(w, found) {
                    break;
                }
                let Some(maker) = ao::action_creator(w, found) else {
                    // A maker that has left is forgotten: the walk stops at the object, the giver.
                    break;
                };
                found = maker;
                depth -= 1;
            }
        }
        if ao::action_area_effect(w, found) {
            crate::refuse!(
                "{} takes an area effect as its giver, whose id and rarity are not modelled",
                self.row.name
            );
        }
        if keeps_source {
            run.source = ao::action_id(w, found);
        }
        run.rarity = Some(ao::action_rarity(w, found));
        run.packed_level = ao::action_packed_level(w, found);
        self.hand_on(w, me, run.owner, instigator);
        run.phase = RUNNING;
        false
    }

    pub fn hand_on(&self, w: &mut BattleWorld, me: ActionRef, owner: EntityRef, instigator: Option<EntityRef>) {
        let children = ao::action_attached_children(w, owner);
        if children.is_empty() {
            return;
        }
        let run_pass_tick = ao::action_run_pass_tick(w, owner);
        for child in children {
            if run_pass_tick >= 0 && ah::holder_mut(w, child).last_tick == run_pass_tick {
                crate::refuse!(
                    "{} starts in the run pass and hands a run on to a child the pass has stepped, which the game steps at once; not modelled",
                    self.row.name
                );
            }
            let child_owner = ah::owner(w, child).expect("an owned holder");
            let copy = GiantBufferBuffRun::new(child_owner);
            let made = ActionInstance::new(w, me, Run::GiantBufferBuffRun(Box::new(copy)));
            let serial = made.serial;
            ah::list(w, child, made);
            // Gotcha: the copy is listed before it begins; the order is observable.
            let Some(mut taken) = ai::take_run(w, child, serial) else {
                continue;
            };
            let finished = match &mut taken {
                Run::GiantBufferBuffRun(r) => self.begin(w, me, r, instigator),
                _ => unreachable!("the listed copy is a GiantBufferBuff run"),
            };
            ai::put_run(w, child, serial, taken);
            if finished {
                ai::finish_base(w, child, serial);
            }
        }
    }
}
