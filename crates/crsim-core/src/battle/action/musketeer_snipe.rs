//! The evolved Musketeer's snipe: a lasting run that keeps rounds and looks along its unit's lane
//! for an enemy to snipe. Split: musketeer_snipe/hosts.rs holds `MusketeerSnipe.Host`, the
//! `host_*` fns over the host's handle (the owner).

mod hosts;

pub use hosts::*;

use std::sync::Arc;

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder as ah;
use crate::battle::action::action_instance::{self as ai, ActionInstance};
use crate::battle::action::action_owner::{self as ao, name_of};
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::action_run::Run;
use crate::battle::action::battle_action::{Action, ActionId};
use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

const NONE: i32 = MusketeerSnipe::NONE;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "MusketeerSnipe$Columns", rename_all = "camelCase")]
pub struct Columns {
    pub ammo_count: i32,
    pub snipe_side_clip: i32,
    pub locked_target_snipe_side_clip: i32,
    pub snipe_max_range: i32,
    pub snipe_min_range: i32,
    pub snipe_target_filter: Arc<GameObjectFilter>,
    pub ignore_pending_damage_targets: bool,
    pub action_on_snipe: Option<ActionId>,
    pub action_on_out_of_ammo: Option<ActionId>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "MusketeerSnipe", rename_all = "camelCase")]
pub struct MusketeerSnipe {
    pub columns: Columns,
    pub row: ActionRow,
}

impl MusketeerSnipe {
    pub const NONE: i32 = -1;

    pub fn new(row: ActionRow, columns: Columns) -> Self {
        MusketeerSnipe { columns, row }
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
        let host = ao::snipe_host(w, owner, me);
        let run = MusketeerSnipeRun::new(owner, host, self.columns.ammo_count);
        Some(ActionInstance::new(w, me, Run::MusketeerSnipeRun(Box::new(run))))
    }
}

/// The run's action and its columns, read from the instance's tree.
fn snipe_of(w: &mut BattleWorld, holder: EntityRef, serial: u32) -> (ActionRef, Columns) {
    let me = ai::action(w, holder, serial);
    let tree = w.tree(me.tree);
    match tree.get(tree.resolve(me.id)) {
        Action::MusketeerSnipe(a) => (me, a.columns.clone()),
        _ => unreachable!("a MusketeerSnipe run of another action"),
    }
}

/// `snipe` is the instance's action.
#[derive(Clone, Debug, Default)]
pub struct MusketeerSnipeRun {
    pub owner: EntityRef,
    /// The Host (`host_*` fns).
    pub host: EntityRef,
    pub rounds: i32,
    pub locked: bool,
    pub held: i32,
    pub candidate: i32,
}

impl MusketeerSnipeRun {
    pub fn new(owner: EntityRef, host: EntityRef, rounds: i32) -> Self {
        MusketeerSnipeRun { owner, host, rounds, locked: false, held: NONE, candidate: NONE }
    }

    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        if !host_targeting_on(w, self.host) {
            self.held = NONE;
            ao::set_attack_sequence_index(w, self.owner, 0, true);
            return;
        }
        if self.rounds <= 0 {
            ao::set_attack_sequence_index(w, self.owner, 0, true);
            ai::finish(w, holder, serial);
            return;
        }
        let was_locked = self.locked;
        self.locked = false;
        let mut taken = false;
        if !host_lock_target_tagged(w, self.host)
            && !host_reference_locked_by_buff(w, self.host)
            && !host_hits_stopped(w, self.host)
        {
            self.look(w, holder, serial);
            if was_locked && self.held != NONE && self.held == self.candidate {
                host_take(w, self.host, self.held);
                ao::set_attack_sequence_index(w, self.owner, 1, true);
                taken = true;
                self.locked = true;
            } else if self.candidate != NONE {
                let reference = host_reference(w, self.host);
                if reference == NONE || !host_in_row_reach(w, self.host, reference) {
                    let chosen = self.candidate;
                    host_take(w, self.host, chosen);
                    ao::set_attack_sequence_index(w, self.owner, 1, true);
                    taken = true;
                    self.locked = true;
                    self.held = chosen;
                }
            }
        }
        if taken && (!host_lock_target_tagged(w, self.host) || host_reference(w, self.host) == self.held) {
            return;
        }
        if self.held != NONE {
            host_drop_reference(w, self.host);
        }
        self.held = NONE;
        ao::set_attack_sequence_index(w, self.owner, 0, true);
    }

    pub fn look(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let (_, columns) = snipe_of(w, holder, serial);
        if self.candidate != NONE
            && host_validates(w, self.host, self.candidate, columns.ignore_pending_damage_targets)
            && self.across_the_lane(w, holder, serial, self.candidate)
        {
            let reach = columns.snipe_min_range + host_own_radius(w, self.host);
            if host_squared_distance(w, self.host, self.candidate) > reach * reach {
                return;
            }
        }
        self.candidate = NONE;
        for id in host_candidates(
            w,
            self.host,
            columns.locked_target_snipe_side_clip,
            columns.snipe_max_range,
            columns.snipe_min_range,
            &columns.snipe_target_filter,
        ) {
            if host_validates(w, self.host, id, columns.ignore_pending_damage_targets)
                && self.across_the_lane(w, holder, serial, id)
            {
                self.candidate = id;
                return;
            }
        }
    }

    pub fn across_the_lane(&self, w: &mut BattleWorld, holder: EntityRef, serial: u32, id: i32) -> bool {
        let (_, columns) = snipe_of(w, holder, serial);
        let clip = if id == self.held {
            columns.locked_target_snipe_side_clip
        } else {
            columns.snipe_side_clip
        };
        (host_x(w, self.host, id) - host_own_x(w, self.host)).wrapping_abs() < clip + host_radius(w, self.host, id)
    }

    pub fn attack_ended(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        if self.held == NONE {
            return;
        }
        host_raise_lock_target(w, self.host);
        let (me, columns) = snipe_of(w, holder, serial);
        if columns.action_on_snipe.is_some() {
            crate::refuse!(
                "{} schedules ActionOnSnipe on a shot, which is not modelled",
                name_of(w, me)
            );
        }
        self.rounds -= 1;
        if self.rounds != 0 {
            return;
        }
        self.held = NONE;
        host_drop_reference(w, self.host);
        ao::set_attack_sequence_index(w, self.owner, 0, false);
        if columns.action_on_out_of_ammo.is_some() {
            crate::refuse!(
                "{} schedules ActionOnOutOfAmmo on its last round, which is not modelled",
                name_of(w, me)
            );
        }
    }

    pub fn reference_stored(&mut self, w: &mut BattleWorld, _holder: EntityRef, _serial: u32, reference_id: i32) {
        if reference_id != NONE && reference_id == self.held {
            return;
        }
        ao::set_attack_sequence_index(w, self.owner, 0, true);
    }

    pub fn object_left(&mut self, _w: &mut BattleWorld, _holder: EntityRef, _serial: u32, left_id: i32) {
        if self.held == left_id {
            self.held = NONE;
            self.candidate = NONE;
        } else if self.candidate == left_id {
            self.candidate = NONE;
        }
    }
}
