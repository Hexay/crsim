//! An action that checks what caused it and runs one of two actions by the outcome.

use std::sync::Arc;

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_owner;
use crate::battle::unit::entity_filter_subject::EntityFilterSubject;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;
use crate::battle::action::battle_action::ActionId;
use crate::battle::filter::game_object_filter::GameObjectFilter;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "RunIfInstigatorMatches", rename_all = "camelCase")]
pub struct RunIfInstigatorMatches {
    pub filter: Option<Arc<GameObjectFilter>>,
    pub match_ids: Vec<i32>,
    pub on_match: Option<ActionId>,
    pub on_no_match: Option<ActionId>,
    pub row: ActionRow,
}

impl RunIfInstigatorMatches {
    pub fn new(
        row: ActionRow,
        filter: Option<Arc<GameObjectFilter>>,
        match_ids: Vec<i32>,
        on_match: Option<ActionId>,
        on_no_match: Option<ActionId>,
    ) -> Self {
        RunIfInstigatorMatches {
            filter,
            match_ids,
            on_match,
            on_no_match,
            row,
        }
    }

    pub fn reads_side_alone_cause(&self) -> bool {
        false
    }

    /// (start(holder) :67 passes no cause)
    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        holder: EntityRef,
        instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let instigator = instigator?;
        let cause = action_holder::owner(w, instigator).expect("the cause has an owner");
        let owner = action_holder::owner(w, holder).expect("RunIfInstigatorMatches runs on an owner");
        let matches = (match &self.filter {
            None => true,
            Some(filter) => {
                let subject =
                    EntityFilterSubject::new(w, action_owner::action_filter_subject(w, cause));
                filter
                    .matches_by_asker(
                        &subject,
                        action_owner::action_team(w, owner),
                        &action_owner::action_row_name(w, owner),
                        cause == owner,
                    )
                    .unwrap_or_else(|r| std::panic::panic_any(r))
            }
        }) && (self.match_ids.is_empty()
            || self.match_ids.contains(&action_owner::action_unit_global_id(w, cause)));
        let chosen = if matches { self.on_match } else { self.on_no_match };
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
        let chosen_name = chosen.map(|c| w.tree(me.tree).get(c).name().to_owned());
        action_owner::instigator_checked(
            w,
            owner,
            &self.row.name,
            Some(cause),
            chosen_name.as_deref(),
        );
        None
    }
}
