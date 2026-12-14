//! An action that checks whether objects exist and runs one of two actions by the outcome.

use std::sync::Arc;

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_owner;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::battle_action::ActionId;
use crate::battle::filter::filter_subject::{FilterSubject, Subject};
use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "RunIfGameObjectExists", rename_all = "camelCase")]
pub struct RunIfGameObjectExists {
    pub filter: Option<Arc<GameObjectFilter>>,
    pub match_ids: Vec<i32>,
    pub exclude_ids: Vec<i32>,
    pub needed: i32,
    pub on_match: Option<ActionId>,
    pub on_no_match: Option<ActionId>,
    pub row: ActionRow,
}

impl RunIfGameObjectExists {
    pub fn new(
        row: ActionRow,
        filter: Option<Arc<GameObjectFilter>>,
        match_ids: Vec<i32>,
        exclude_ids: Vec<i32>,
        needed: i32,
        on_match: Option<ActionId>,
        on_no_match: Option<ActionId>,
    ) -> Self {
        RunIfGameObjectExists {
            filter,
            match_ids,
            exclude_ids,
            needed,
            on_match,
            on_no_match,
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
        let filter = self.filter.as_ref()?;
        let owner =
            action_holder::owner(w, holder).expect("RunIfGameObjectExists runs on an owner");
        let matched = {
            let census = action_owner::census(w, owner);
            let found: Vec<Subject<'_>> = census
                .objects
                .iter()
                .filter(|object| {
                    filter
                        .matches(*object, census.team, &census.row_name)
                        .unwrap_or_else(|r| std::panic::panic_any(r))
                })
                .copied()
                .collect();
            self.matches(&found)
        };
        let chosen = if matched { self.on_match } else { self.on_no_match };
        if let Some(chosen) = chosen {
            action_holder::schedule_caused(
                w,
                holder,
                me.sibling(chosen),
                OWN_DELAY,
                false,
                Some(holder),
            );
        }
        None
    }

    pub fn matches(&self, found: &[Subject<'_>]) -> bool {
        if found.is_empty() {
            return false;
        }
        if !self.exclude_ids.is_empty() {
            for object in found {
                if self.exclude_ids.contains(&global_id(object)) {
                    return false;
                }
            }
        }
        if self.match_ids.is_empty() {
            return found.len() as i64 >= i64::from(self.needed.max(1));
        }
        let mut count = 0;
        for object in found {
            if self.match_ids.contains(&global_id(object)) {
                count += 1;
            }
            if count >= self.needed {
                return true;
            }
        }
        false
    }
}

/// `object.rowGlobalId()`, refusing a row that carries none.
fn global_id(object: &Subject<'_>) -> i32 {
    object.row_global_id().unwrap_or_else(|r| std::panic::panic_any(r))
}
