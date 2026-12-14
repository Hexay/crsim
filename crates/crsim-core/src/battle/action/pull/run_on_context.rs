//! ActionRunActionOnObjectsInContext: starts its action once per object the context lists under
//! Key, on that object, caused by the runner and handed the same context. The action is built on
//! the runner's binding, so its expressions read the runner (the pull area's x and y).

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::entity_holder;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::{area_effect_entity, world_entity};
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "RunOnContext", rename_all = "camelCase")]
pub struct RunOnContext {
    pub row: ActionRow,
    pub key: i32,
    pub action: String,
}

impl RunOnContext {
    pub fn new(row: ActionRow, key: i32, action: String) -> Self {
        RunOnContext { row, key, action }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        _me: ActionRef,
        holder: EntityRef,
        _instigator: Option<EntityRef>,
        context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let name = &self.row.name;
        let Some(context) = context else {
            crate::refuse!("{name} runs on a context list with no action context, not modelled");
        };
        let owner = action_holder::owner(w, holder).expect("a run on the context runs on an owner");
        // An object gone since the claim leaves the list, so each pull's k and N count the rest
        // (crafts PE330/PE360/PE377; skipping it in place shifts their landings).
        let listed: Vec<EntityRef> = w
            .context(context)
            .list(self.key)
            .iter()
            .copied()
            .filter(|&o| entity_holder::is_listed(w, o))
            .collect();
        w.context_mut(context).write_list(self.key, listed.clone());
        for object in listed {
            let built = if w.as_aoe(owner).is_some() {
                area_effect_entity::build_action(w, owner, &self.action)
            } else {
                world_entity::build_action(w, owner, &self.action)
            };
            let on = world_entity::action_holder(w, object);
            action_holder::schedule_with_context(w, on, built, OWN_DELAY, false, Some(holder), Some(context));
        }
        None
    }
}
