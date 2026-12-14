//! The hero Mega Minion's hand-over: the mark it reads, the warp it launches, its deploy actions,
//! its return and the warp window's keys.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder::{self as ah, OWN_DELAY};
use crate::battle::action::action_instance::{self as ai, ActionInstance};
use crate::battle::action::action_owner as ao;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::action_run::Run;
use crate::battle::action::battle_action::{defaults, Action, ActionId};
use crate::battle::action::set_indicator_on_target::{self as mark, Candidate};
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::combat_gate;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state;

pub const DEFAULT_ACTIVE_KEY: &str = "WarpWindowActive";
pub const DEFAULT_ORIGIN_X_KEY: &str = "WarpWindowOriginX";
pub const DEFAULT_ORIGIN_Y_KEY: &str = "WarpWindowOriginY";
const TICK_MS: i32 = 50;
const IDLE: i32 = 0;
const FLYING: i32 = 1;
const WAITING: i32 = 2;
const RETURNING: i32 = 3;

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "MegaMinionHeroAbility$Columns",
    rename_all = "camelCase"
)]
pub struct MegaMinionHeroAbilityColumns {
    pub mark_row: String,
    pub action_to_execute: Option<String>,
    pub no_target_on_deploy: Option<ActionId>,
    pub has_target_on_deploy: Option<ActionId>,
    pub return_to_origin: bool,
    pub return_on_target_death: bool,
    pub return_delay_ms: i32,
    pub return_warp_row: Option<String>,
    pub active_key: i32,
    pub origin_x_key: i32,
    pub origin_y_key: i32,
}

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "MegaMinionHeroAbility",
    rename_all = "camelCase"
)]
pub struct MegaMinionHeroAbility {
    pub row: ActionRow,
    pub columns: MegaMinionHeroAbilityColumns,
}

/// `handOver.columns`: the hand-over's columns, read from its tree.
fn columns_of(w: &BattleWorld, hand_over: ActionRef) -> MegaMinionHeroAbilityColumns {
    let tree = w.tree(hand_over.tree);
    match tree.get(tree.resolve(hand_over.id)) {
        Action::MegaMinionHeroAbility(a) => a.columns.clone(),
        _ => unreachable!("a MegaMinionHeroAbility run on another action"),
    }
}

impl MegaMinionHeroAbility {
    pub fn new(row: ActionRow, columns: MegaMinionHeroAbilityColumns) -> Self {
        MegaMinionHeroAbility { row, columns }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        holder: EntityRef,
        _instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let owner = ah::owner(w, holder).expect("an owned holder");
        let host = ao::mark_host(w, owner, me);
        let run = MegaMinionHeroAbilityRun::new(me, host);
        Some(ActionInstance::new(w, me, Run::MegaMinionHeroAbilityRun(Box::new(run))))
    }
}

pub fn listed(w: &BattleWorld, holder: EntityRef, row: Option<&str>) -> Option<u32> {
    let row = row?;
    let running = &ah::holder(w, holder)?.running;
    for run in running {
        let tree = w.tree(run.action.tree);
        if defaults::singleton(&tree, run.action.id) && tree.get(run.action.id).name() == row {
            return Some(run.serial);
        }
    }
    None
}

/// `mark.target()` of the listed SetIndicatorOnTarget run `serial`; None when the listed run is
/// another class.
fn mark_target(w: &mut BattleWorld, holder: EntityRef, serial: u32) -> Option<Option<Candidate>> {
    match &ai::listed(w, holder, serial).run {
        Run::SetIndicatorOnTargetRun(r) => Some(r.target.clone()),
        _ => None,
    }
}

/// `MegaMinionHeroAbility.Run`.
#[derive(Clone, Debug, Default)]
pub struct MegaMinionHeroAbilityRun {
    pub hand_over: ActionRef,
    /// The `SetIndicatorOnTarget.Host`: the owner.
    pub host: EntityRef,
    pub warp_requested: bool,
    pub target: Option<Candidate>,
    pub target_x: i32,
    pub target_y: i32,
    pub state: i32,
    pub origin_x: i32,
    pub origin_y: i32,
    pub wait_tick: i32,
    /// The battle tick `return_launches` first saw the return due.
    pub due_seen_tick: Option<i32>,
}

impl MegaMinionHeroAbilityRun {
    pub fn new(hand_over: ActionRef, host: EntityRef) -> Self {
        MegaMinionHeroAbilityRun { hand_over, host, state: IDLE, ..Default::default() }
    }

    pub fn retrigger(
        &mut self,
        _w: &mut BattleWorld,
        _holder: EntityRef,
        _serial: u32,
        _instigator: Option<EntityRef>,
    ) {
        self.warp_requested = true;
    }

    pub fn object_left(&mut self, w: &mut BattleWorld, _holder: EntityRef, _serial: u32, left_id: i32) {
        if self.target.as_ref().is_some_and(|t| t.id(w) == left_id) {
            self.target = None;
        }
    }

    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let columns = columns_of(w, self.hand_over);
        let mark = listed(w, holder, Some(&columns.mark_row));
        let Some(mark) = mark.filter(|&m| mark_target(w, holder, m).is_some()) else {
            ai::finish_base(w, holder, serial);
            return;
        };
        // The warp window, written before the state moves: a step sees the state the last left.
        if let Some(context) = ai::context(w, holder, serial) {
            let board = w.context_mut(context);
            board.write(false, columns.active_key, if self.state != IDLE { 1 } else { 0 });
            if self.state != IDLE {
                board.write(false, columns.origin_x_key, self.origin_x);
                board.write(false, columns.origin_y_key, self.origin_y);
            }
        }
        let owner = ah::owner(w, holder).expect("an owned holder");
        match self.state {
            IDLE => self.idle(w, holder, serial, mark),
            FLYING => {
                if listed(w, holder, columns.action_to_execute.as_deref()).is_none() {
                    self.state = WAITING;
                    self.wait_tick = ao::action_clock(w, owner, self.hand_over).get_as_int(w);
                }
            }
            WAITING => {
                if self.return_launches(w, holder, serial) {
                    // The return flies to the origin with no target, listed and started like the warp.
                    let row = columns.return_warp_row.as_deref();
                    let warp = ao::launch_warp(w, owner, self.hand_over, row, None, self.origin_x, self.origin_y);
                    if let Some(warp) = warp {
                        ah::list(w, holder, warp);
                    }
                    self.state = RETURNING;
                }
            }
            RETURNING if listed(w, holder, columns.return_warp_row.as_deref()).is_none() => {
                self.state = IDLE;
            }
            _ => {}
        }
    }

    /// (`mark` is the mark run's serial).
    pub fn idle(&mut self, w: &mut BattleWorld, holder: EntityRef, _serial: u32, mark: u32) {
        let columns = columns_of(w, self.hand_over);
        let owner = ah::owner(w, holder).expect("an owned holder");
        let marked = mark_target(w, holder, mark).flatten();
        if marked.is_some() {
            self.target = marked;
        } else if self.target.as_ref().is_some_and(|t| !ao::live_object(w, owner, t.id(w))) {
            // A target kept from before is dropped once it is gone from the battle.
            self.target = None;
        }
        if let Some(target) = &self.target {
            self.target_x = target.x(w);
            self.target_y = target.y(w);
        }
        if mark::host_state(w, self.host) == grid_entity_state::DEPLOYING {
            let deploy = if self.target.is_none() {
                columns.no_target_on_deploy
            } else {
                columns.has_target_on_deploy
            };
            if let Some(deploy) = deploy {
                ah::schedule_caused(w, holder, self.hand_over.sibling(deploy), OWN_DELAY, false, Some(holder));
            }
        }
        if self.warp_requested {
            self.origin_x = mark::host_x(w, self.host);
            self.origin_y = mark::host_y(w, self.host);
            // The warp is built with the target and its last position, listed and started; the run
            // pass reaches it in this same pass, as it is listed after this run.
            let row = columns.action_to_execute.as_deref();
            let target = self.target.clone();
            let warp = ao::launch_warp(w, owner, self.hand_over, row, target.as_ref(), self.target_x, self.target_y);
            if let Some(warp) = warp {
                ah::list(w, holder, warp);
            }
            self.warp_requested = false;
            self.due_seen_tick = None;
            if columns.return_to_origin && columns.return_warp_row.is_some() {
                self.state = FLYING;
            }
        }
    }


    /// Native-derived: client 17.456 launches the return the tick after it is first seen due, and not
    /// while the unit is stunned (attack speed zero); a stun restarts that tick.
    fn return_launches(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) -> bool {
        let due = self.return_due(w, holder, serial);
        if !w.holder.late_return {
            return due;
        }
        let owner = ah::owner(w, holder).expect("an owned holder");
        let stunned = w.as_we(owner).is_some_and(|e| e.buffs.hit_speed(combat_gate::HIT_SPEED_STEP_MS) == 0);
        if !due || stunned {
            self.due_seen_tick = None;
            return false;
        }
        *self.due_seen_tick.get_or_insert(w.tick) != w.tick
    }

    pub fn return_due(&mut self, w: &mut BattleWorld, holder: EntityRef, _serial: u32) -> bool {
        let columns = columns_of(w, self.hand_over);
        let owner = ah::owner(w, holder).expect("an owned holder");
        if columns.return_on_target_death
            && self.target.as_ref().is_none_or(|t| !ao::live_object(w, owner, t.id(w)))
        {
            return true;
        }
        if columns.return_delay_ms < 1 {
            // With no delay the return waits only for the target's death, when the row asks for it.
            return !columns.return_on_target_death;
        }
        let now = ao::action_clock(w, owner, self.hand_over).get_as_int(w);
        (now - self.wait_tick) * TICK_MS >= columns.return_delay_ms
    }
}
