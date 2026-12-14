//! A resolver write: its resolver's parts (none without a resolver), its board, its default value
//! and its result key.

use std::sync::Arc;

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_owner;
use crate::battle::action::run_on_resolved_objects;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;
use crate::battle::action::run_on_resolved_objects::ConeShape;
use crate::battle::filter::game_object_filter::GameObjectFilter;

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "WriteResolverResultToContext$Columns",
    rename_all = "camelCase"
)]
pub struct WriteResolverResultToContextColumns {
    pub resolver: Option<String>,
    pub filter: Option<Arc<GameObjectFilter>>,
    pub cone: Option<ConeShape>,
    pub strategies: Vec<String>,
    pub use_scratch: bool,
    pub default_value: i32,
    pub key: i32,
}

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "WriteResolverResultToContext",
    rename_all = "camelCase"
)]
pub struct WriteResolverResultToContext {
    pub row: ActionRow,
    pub columns: WriteResolverResultToContextColumns,
}

impl WriteResolverResultToContext {
    pub fn new(row: ActionRow, columns: WriteResolverResultToContextColumns) -> Self {
        WriteResolverResultToContext { row, columns }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        holder: EntityRef,
        _instigator: Option<EntityRef>,
        context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let c = &self.columns;
        let context = context.filter(|_| c.key != 0)?;
        let mut value = c.default_value;
        if let Some(resolver) = &c.resolver {
            let owner = action_holder::owner(w, holder)
                .expect("WriteResolverResultToContext runs on an owner");
            let host = action_owner::resolved_objects_host(w, owner, me);
            let filter = c.filter.as_deref().expect("a resolver has a filter");
            let pool = match &c.cone {
                None => run_on_resolved_objects::host_candidates(w, host, me, filter),
                Some(cone) => {
                    run_on_resolved_objects::host_candidates_in_cone(w, host, me, filter, cone)
                }
            };
            let found = run_on_resolved_objects::pick(
                w,
                host,
                me,
                pool,
                &c.strategies,
                &self.row.name,
                resolver,
            );
            if let Some(found) = found {
                value = found.id(w);
            }
        }
        w.context_mut(context).write(c.use_scratch, c.key, value);
        None
    }
}
