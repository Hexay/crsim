//! An action that schedules one action when another member of its owner's group matches its
//! filter, another when none does.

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
#[serde(
    tag = "$class",
    rename = "RunIfUnitGroupContains",
    rename_all = "camelCase"
)]
pub struct RunIfUnitGroupContains {
    pub row: ActionRow,
    pub filter: Arc<GameObjectFilter>,
    pub on_match: Option<ActionId>,
    pub on_no_match: Option<ActionId>,
}

impl RunIfUnitGroupContains {
    pub fn new(
        row: ActionRow,
        filter: Arc<GameObjectFilter>,
        on_match: Option<ActionId>,
        on_no_match: Option<ActionId>,
    ) -> Self {
        RunIfUnitGroupContains {
            row,
            filter,
            on_match,
            on_no_match,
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
        let owner = action_holder::owner(w, holder).expect("RunIfUnitGroupContains runs on an owner");
        let chain = action_owner::group_chain(w, owner);
        if !chain.grouped {
            return None;
        }
        let mut matched = false;
        for member in &chain.members {
            if !member.is_self
                && self
                    .filter
                    .matches(
                        &EntityFilterSubject::new(w, member.subject),
                        chain.team,
                        &chain.row_name,
                    )
                    .unwrap_or_else(|r| std::panic::panic_any(r))
            {
                matched = true;
                break;
            }
        }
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
}
