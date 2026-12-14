//! The evolved Rage Barbarian's ghost wait: its two buffs, its action, delay and portal time, and
//! the action run as it is about to die; its run and the Host it asks (the owner character).

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::action_instance::{self as instance, ActionInstance};
use crate::battle::action::action_owner::{self, name_of};
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::action_run::Run;
use crate::battle::action::battle_action::{Action, ActionId};
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_entity as ch;
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "LumberjackGhostWait$Columns",
    rename_all = "camelCase"
)]
pub struct LumberjackGhostWaitColumns {
    pub buff_to_consider: Option<String>,
    pub buff_override: Option<String>,
    pub action_to_execute: Option<ActionId>,
    pub delay_ms: i32,
    pub portal_timer_ms: i32,
    pub on_about_to_die: Option<ActionId>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "LumberjackGhostWait",
    rename_all = "camelCase"
)]
pub struct LumberjackGhostWait {
    pub row: ActionRow,
    pub columns: LumberjackGhostWaitColumns,
}

impl LumberjackGhostWait {
    pub fn new(row: ActionRow, columns: LumberjackGhostWaitColumns) -> Self {
        LumberjackGhostWait { row, columns }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        holder: EntityRef,
        _instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let owner = action_holder::owner(w, holder)?;
        let host = action_owner::lumberjack_ghost_host(w, owner, me);
        if !host_row_sets_no_damage(w, host) {
            crate::refuse!(
                "{} raises NO_DAMAGE on {}, whose row does not set it, as a code tag, which is not modelled",
                name_of(w, me),
                host_name(w, host)
            );
        }
        let run = LumberjackGhostWaitRun::new(host);
        Some(ActionInstance::new(w, me, Run::LumberjackGhostWaitRun(Box::new(run))))
    }
}

const STEP_MS: i32 = 50;
const NO_INSTANCE: i32 = -1;

pub fn host_name(w: &BattleWorld, host: EntityRef) -> String {
    ch::lumberjack_ghost_name(w, host)
}

pub fn host_row_sets_no_damage(w: &BattleWorld, host: EntityRef) -> bool {
    ch::lumberjack_ghost_row_sets_no_damage(w, host)
}

pub fn host_renew_spawn_immunity(w: &mut BattleWorld, host: EntityRef) {
    ch::lumberjack_ghost_renew_spawn_immunity(w, host);
}

pub fn host_first_remaining_ms(w: &BattleWorld, host: EntityRef, buff: &str) -> i32 {
    ch::lumberjack_ghost_first_remaining_ms(w, host, buff)
}

pub fn host_carries(w: &BattleWorld, host: EntityRef, buff: &str) -> bool {
    ch::lumberjack_ghost_carries(w, host, buff)
}

/// `LumberjackGhostWait.Run`; `host` is the owner (its Host).
#[derive(Clone, Debug, Default)]
pub struct LumberjackGhostWaitRun {
    pub host: EntityRef,
    pub timer_ms: i32,
    pub armed: bool,
    pub about_to_die: bool,
}

/// The run's action and its row's columns.
fn row(w: &mut BattleWorld, holder: EntityRef, serial: u32) -> (ActionRef, LumberjackGhostWaitColumns) {
    let action = instance::action(w, holder, serial);
    let tree = w.tree(action.tree);
    let Action::LumberjackGhostWait(row) = tree.get(tree.resolve(action.id)) else {
        unreachable!("a LumberjackGhostWait run's action is a LumberjackGhostWait")
    };
    (action, row.columns.clone())
}

impl LumberjackGhostWaitRun {
    pub fn new(host: EntityRef) -> Self {
        LumberjackGhostWaitRun { host, timer_ms: 0, armed: false, about_to_die: false }
    }

    pub fn offered_buff(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32, buff: String) -> String {
        let (_, columns) = row(w, holder, serial);
        if columns.buff_override.as_deref() == Some(buff.as_str()) {
            self.armed = true;
            return columns.buff_to_consider.expect("a ghost wait that swaps a buff has one to consider");
        }
        buff
    }

    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        if !self.armed {
            return;
        }
        let (action, columns) = row(w, holder, serial);
        let buff = columns.buff_to_consider.as_deref().expect("a buff to consider");
        host_renew_spawn_immunity(w, self.host);
        let remaining = host_first_remaining_ms(w, self.host, buff);
        let to_death = if remaining == NO_INSTANCE { NO_INSTANCE } else { remaining + columns.delay_ms };
        let was_about_to_die = self.about_to_die;
        if to_death >= columns.portal_timer_ms {
            self.about_to_die = false;
        } else {
            self.about_to_die = true;
            if !was_about_to_die && let Some(about) = columns.on_about_to_die {
                action_holder::schedule_caused(w, holder, action.sibling(about), OWN_DELAY, false, Some(holder));
            }
        }
        if host_carries(w, self.host, buff) {
            self.timer_ms = 0;
            return;
        }
        self.timer_ms += STEP_MS;
        if self.timer_ms >= columns.delay_ms {
            if let Some(execute) = columns.action_to_execute {
                action_holder::schedule_caused(w, holder, action.sibling(execute), OWN_DELAY, false, Some(holder));
            }
            instance::finish_base(w, holder, serial);
        }
    }
}
