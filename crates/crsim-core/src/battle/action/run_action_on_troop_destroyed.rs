//! An action whose run listens for destroyed objects and runs its action for each that matches.
//! The Host's calls are `host_*` fns over the host's handle (a WorldEntity) and the action; a
//! listening run is named by its holder and serial (`Listener.destroyed` is
//! `RunActionOnTroopDestroyedRun::destroyed`).

use std::sync::Arc;

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::action_instance::{self as instance, ActionInstance};
use crate::battle::action::action_owner;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::action_run::Run;
use crate::battle::action::battle_action::{Action, ActionId};
use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::entity_filter_subject::EntityFilterSubject;
use crate::battle::unit::world_entity;
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "RunActionOnTroopDestroyed", rename_all = "camelCase")]
pub struct RunActionOnTroopDestroyed {
    pub action_to_run: Option<ActionId>,
    pub filter: Option<Arc<GameObjectFilter>>,
    pub match_only_own_spawned_troops: bool,
    pub match_only_from_same_owner_index: bool,
    pub row: ActionRow,
}

impl RunActionOnTroopDestroyed {
    pub fn new(
        row: ActionRow,
        action_to_run: Option<ActionId>,
        filter: Option<Arc<GameObjectFilter>>,
        match_only_own_spawned_troops: bool,
        match_only_from_same_owner_index: bool,
    ) -> Self {
        RunActionOnTroopDestroyed {
            action_to_run,
            filter,
            match_only_own_spawned_troops,
            match_only_from_same_owner_index,
            row,
        }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        holder: EntityRef,
        _instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let owner = action_holder::owner(w, holder).expect("a troop-destroyed listener runs on an owner");
        let host = action_owner::troop_destroyed_host(w, owner, me);
        let run = RunActionOnTroopDestroyedRun::new(holder, host);
        let made = ActionInstance::new(w, me, Run::RunActionOnTroopDestroyedRun(Box::new(run)));
        host_listen(w, host, me, made.serial);
        Some(made)
    }
}

/// A listening run: `listener` is the run's serial, listed on the host's holder.
pub fn host_listen(w: &mut BattleWorld, host: EntityRef, action: ActionRef, listener: u32) {
    world_entity::troop_destroyed_listen(w, host, action, listener);
}

pub fn host_unlisten(w: &mut BattleWorld, host: EntityRef, action: ActionRef, listener: u32) {
    world_entity::troop_destroyed_unlisten(w, host, action, listener);
}

pub fn host_side(w: &BattleWorld, host: EntityRef) -> i32 {
    world_entity::troop_destroyed_side(w, host)
}

pub fn host_team(w: &BattleWorld, host: EntityRef) -> i32 {
    world_entity::troop_destroyed_team(w, host)
}

pub fn host_row_name(w: &BattleWorld, host: EntityRef) -> String {
    world_entity::troop_destroyed_row_name(w, host)
}

/// `RunActionOnTroopDestroyed.Run`: listens for destroyed objects on its host.
#[derive(Clone, Debug, Default)]
pub struct RunActionOnTroopDestroyedRun {
    pub holder: EntityRef,
    pub host: EntityRef,
    pub spawned: Vec<i32>,
    /// Starts true (`new` sets it).
    pub listening: bool,
}

/// The run's action and its row's columns, read from the instance's action.
fn row(w: &mut BattleWorld, holder: EntityRef, serial: u32) -> (ActionRef, RunActionOnTroopDestroyed) {
    let action = instance::action(w, holder, serial);
    let tree = w.tree(action.tree);
    let Action::RunActionOnTroopDestroyed(row) = tree.get(tree.resolve(action.id)) else {
        unreachable!("a RunActionOnTroopDestroyed run's action is a RunActionOnTroopDestroyed")
    };
    (action, row.clone())
}

impl RunActionOnTroopDestroyedRun {
    pub fn new(holder: EntityRef, host: EntityRef) -> Self {
        RunActionOnTroopDestroyedRun { holder, host, spawned: Vec::new(), listening: true }
    }

    pub fn update(&mut self, _w: &mut BattleWorld, _holder: EntityRef, _serial: u32) {
        // The run does nothing a step: all its work is in the notices.
    }

    pub fn child_spawned(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32, child_id: i32) {
        let (_, row) = row(w, holder, serial);
        if row.match_only_own_spawned_troops {
            self.spawned.push(child_id);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn destroyed(
        &mut self,
        w: &mut BattleWorld,
        holder: EntityRef,
        serial: u32,
        destroyed: EntityRef,
        id: i32,
        side: i32,
        cause: Option<EntityRef>,
    ) {
        let (action, row) = row(w, holder, serial);
        if row.match_only_own_spawned_troops {
            match self.spawned.iter().position(|&s| s == id) {
                Some(at) => {
                    self.spawned.remove(at);
                }
                None => return,
            }
        }
        if row.match_only_from_same_owner_index && host_side(w, self.host) != side {
            return;
        }
        if let Some(filter) = &row.filter {
            let (team, name) = (host_team(w, self.host), host_row_name(w, self.host));
            let subject = EntityFilterSubject::new(w, destroyed);
            if !filter.matches(&subject, team, &name).unwrap_or_else(|r| std::panic::panic_any(r)) {
                return;
            }
        }
        if let Some(to_run) = row.action_to_run {
            action_holder::schedule_caused(w, self.holder, action.sibling(to_run), OWN_DELAY, false, cause);
        }
    }

    pub fn stop(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        if self.listening {
            let action = instance::action(w, holder, serial);
            host_unlisten(w, self.host, action, serial);
            self.listening = false;
        }
        self.spawned.clear();
    }
}
