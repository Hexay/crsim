//! ActionClaimLocksOnResolvedGameObjects: resolves up to Amount objects, ranked by the resolver's
//! strategies, claims each for the lock duration and lists them on the context under ResultKey.

use std::sync::Arc;

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder::{self, TICK_MS};
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_owner;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::functions::IntSupplier;
use crate::battle::action::run_on_resolved_objects::{self, ConeShape};
use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

const CLAIM_CHANNEL: i32 = 0;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "ClaimLocks$Columns", rename_all = "camelCase")]
pub struct ClaimLocksColumns {
    pub resolver: String,
    pub filter: Arc<GameObjectFilter>,
    pub cone: Option<ConeShape>,
    pub strategies: Vec<String>,
    pub amount: i32,
    pub lock_ms: IntSupplier,
    pub result_key: i32,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "ClaimLocks", rename_all = "camelCase")]
pub struct ClaimLocks {
    pub row: ActionRow,
    pub columns: ClaimLocksColumns,
}

impl ClaimLocks {
    pub fn new(row: ActionRow, columns: ClaimLocksColumns) -> Self {
        ClaimLocks { row, columns }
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
        let name = &self.row.name;
        let Some(context) = context else {
            crate::refuse!("{name} claims with no action context, not modelled");
        };
        let owner = action_holder::owner(w, holder).expect("a claim runs on an owner");
        let host = action_owner::resolved_objects_host(w, owner, me);
        let pool = match &c.cone {
            None => run_on_resolved_objects::host_candidates(w, host, me, &c.filter),
            Some(cone) => run_on_resolved_objects::host_candidates_in_cone(w, host, me, &c.filter, cone),
        };
        let found =
            run_on_resolved_objects::ranked(w, host, me, &pool, &c.strategies, c.amount, name, &c.resolver);
        let lock_ms = c.lock_ms.get_as_int(w);
        let until = w.tick + lock_ms / TICK_MS;
        // libg 0x1199c54: each object is a real channel-0 lock request (0x13044c8), listed only when accepted, so a
        // hook (0x12b664c) can't take what the pull holds. No claim row sets Priority: 0.
        let claimer = w.base_id(owner);
        let objects: Vec<EntityRef> = found
            .into_iter()
            .map(|f| f.entity)
            .filter(|&object| {
                let id = w.base_id(object);
                w.locks().request_timed(claimer, id, CLAIM_CHANNEL, 0, lock_ms)
            })
            .collect();
        for &object in &objects {
            // No native has two claimers on one target: what the second claim gets is unknown.
            if w.claims.get(&object).is_some_and(|&held| held > w.tick) {
                crate::refuse!("{name} claims {}, which another claim holds, not modelled", w.we(object).name());
            }
            w.claims.insert(object, until);
        }
        w.context_mut(context).write_list(c.result_key, objects);
        None
    }
}
