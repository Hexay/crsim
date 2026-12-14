//! An action that runs its row on every member of its owner's group its filter matches, built
//! for each.

use std::sync::Arc;

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_owner;
use crate::battle::action::group_chain;
use crate::battle::unit::entity_filter_subject::EntityFilterSubject;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;
use crate::battle::filter::game_object_filter::GameObjectFilter;

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "RunOnMatchingUnitsInGroup",
    rename_all = "camelCase"
)]
pub struct RunOnMatchingUnitsInGroup {
    pub row: ActionRow,
    pub filter: Arc<GameObjectFilter>,
    pub action_to_run: Option<String>,
    /// Client 17.456: the runner is the filter's asker, so Self excludes it (AQ evo natives);
    /// otherwise a Self filter refuses.
    #[serde(skip)]
    pub runner_asks: bool,
}

impl RunOnMatchingUnitsInGroup {
    pub fn new(
        row: ActionRow,
        filter: Arc<GameObjectFilter>,
        action_to_run: Option<String>,
        runner_asks: bool,
    ) -> Self {
        RunOnMatchingUnitsInGroup {
            row,
            filter,
            action_to_run,
            runner_asks,
        }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        _me: ActionRef,
        holder: EntityRef,
        instigator: Option<EntityRef>,
        context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let owner =
            action_holder::owner(w, holder).expect("RunOnMatchingUnitsInGroup runs on an owner");
        // Natives only ask with runner = owner = instigator (the AQ evo's own cast); where they part, no native says which asks.
        let asks_self = self.filter.filter_self || self.filter.match_self;
        if self.runner_asks && asks_self && instigator != Some(owner) {
            crate::refuse!("{} asks a Self filter for a run whose instigator is not its owner: no native", self.row.name);
        }
        let chain = action_owner::group_chain(w, owner);
        let action_to_run = self.action_to_run.as_deref().filter(|_| chain.grouped)?;
        for member in &chain.members {
            let matched = {
                let subject = EntityFilterSubject::new(w, member.subject);
                if self.runner_asks {
                    self.filter.matches_by_asker(&subject, chain.team, &chain.row_name, member.is_self)
                } else {
                    self.filter.matches(&subject, chain.team, &chain.row_name)
                }
            }
            .unwrap_or_else(|r| std::panic::panic_any(r));
            if matched {
                let action = group_chain::member_actions(w, member, action_to_run);
                action_holder::schedule_with_context(
                    w,
                    member.holder,
                    action,
                    0,
                    false,
                    Some(holder),
                    context,
                );
            }
        }
        None
    }
}
