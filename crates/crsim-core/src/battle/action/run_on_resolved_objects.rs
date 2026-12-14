//! A run on what a target resolver finds: its filter, shape and strategies, how many objects and
//! the names of its two actions. ConeShape, which only the resolver classes hold, is in
//! `run_on_resolved_objects/cone_shape.rs`. The Host is the asker's `EntityRef` plus the action
//! (the WorldResolvedObjectsHost fields); its `host_*` fns build a `WorldResolvedObjectsHost`.
//! Split: run_on_resolved_objects/pick.rs holds pick, ranked and ties.

pub mod cone_shape;
mod current_target;
mod pick;

use std::sync::Arc;

use serde::Serialize;

pub use cone_shape::ConeShape;
pub use pick::{pick, ranked};

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_owner::{self, name_of};
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::set_indicator_on_target::{Candidate, FURTHEST_TARGET, LOWEST_MAX_HP};
use crate::battle::data::client_17_456;
use crate::battle::data::failure::{Built, Failure};
use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::world_resolved_objects_host::WorldResolvedObjectsHost;
use crate::pathfinding::grid_entities::EntityRef;

pub const CLOSEST_TARGET: &str = "RESOLVER_STRATEGY_CLOSEST_TARGET";
pub const HIGHEST_CURR_HP: &str = "RESOLVER_STRATEGY_HIGHEST_CURR_HP";

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "RunOnResolvedObjects$Columns", rename_all = "camelCase")]
pub struct RunOnResolvedObjectsColumns {
    pub resolver: String,
    pub filter: Arc<GameObjectFilter>,
    pub cone: Option<ConeShape>,
    pub strategies: Vec<String>,
    pub amount: i32,
    pub action: Option<String>,
    pub no_objects_action: Option<String>,
    pub run_actions_on_self: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "RunOnResolvedObjects", rename_all = "camelCase")]
pub struct RunOnResolvedObjects {
    pub row: ActionRow,
    pub columns: RunOnResolvedObjectsColumns,
}

impl RunOnResolvedObjects {
    pub fn new(row: ActionRow, columns: RunOnResolvedObjectsColumns) -> Self {
        RunOnResolvedObjects { row, columns }
    }
}

/// a strategy the pick does not rank by fails the build.
pub fn check_strategy(strategy: &str, action: &str, resolver: &str) -> Built<()> {
    if strategy != CLOSEST_TARGET
        && strategy != HIGHEST_CURR_HP
        && strategy != FURTHEST_TARGET
        && strategy != LOWEST_MAX_HP
    {
        return Err(Failure::unsupported(format!(
            "{action} resolves through {resolver} by {strategy}, which is not modelled"
        )));
    }
    Ok(())
}

/// `checkStrategy` at run time: the same test, refusing.
fn check_strategy_in_step(strategy: &str, action: &str, resolver: &str) {
    if check_strategy(strategy, action, resolver).is_err() {
        crate::refuse!("{action} resolves through {resolver} by {strategy}, which is not modelled");
    }
}

impl RunOnResolvedObjects {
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
        let owner = action_holder::owner(w, holder).expect("RunOnResolvedObjects runs on an owner");
        let host = action_owner::resolved_objects_host(w, owner, me);
        if c.amount < 1 {
            crate::refuse!("{name} resolves {} objects, which is not modelled", c.amount);
        }
        let found = if current_target::leads(w, &c.strategies) {
            current_target::resolve(w, owner, me, c.amount, name)
        } else {
            self.resolve(w, host, me)
        };
        if found.is_empty() {
            if let Some(no_objects) = &c.no_objects_action {
                host_schedule_on_owner(w, host, me, no_objects, Some(holder), context);
            }
            return None;
        }
        if let Some(action) = &c.action {
            for target in &found {
                if c.run_actions_on_self {
                    let cause = target.holder(w);
                    host_schedule_on_owner(w, host, me, action, Some(cause), context);
                } else {
                    host_schedule(w, host, me, target, action, Some(holder), context);
                }
            }
        }
        None
    }

    /// The filter and shape pool ranked by the strategies: the best one, or up to Amount.
    fn resolve(&self, w: &mut BattleWorld, host: EntityRef, me: ActionRef) -> Vec<Candidate> {
        let c = &self.columns;
        let name = &self.row.name;
        let pool = match &c.cone {
            None => host_candidates(w, host, me, &c.filter),
            Some(cone) => host_candidates_in_cone(w, host, me, &c.filter, cone),
        };
        if c.amount == 1 {
            return pick(w, host, me, pool, &c.strategies, name, &c.resolver).into_iter().collect();
        }
        // 16.635 keeps the refusal (census parity); 17.456's many pick.
        if let Some(action) = &c.action
            && !w.records.as_ref().is_some_and(|r| client_17_456::plays(r.tables().version()))
        {
            crate::refuse!("{name} runs {action} on up to {} objects, whose order is not modelled", c.amount);
        }
        for strategy in &c.strategies {
            check_strategy_in_step(strategy, name, &c.resolver);
        }
        ranked(w, host, me, &pool, &c.strategies, c.amount, name, &c.resolver)
    }
}

fn world_host(w: &mut BattleWorld, host: EntityRef, action: ActionRef) -> WorldResolvedObjectsHost<'_> {
    WorldResolvedObjectsHost { w, action, asker: host }
}

/// (WorldResolvedObjectsHost:56 wraps each in a MarkCandidate named after the action).
pub fn host_candidates(
    w: &mut BattleWorld,
    host: EntityRef,
    action: ActionRef,
    filter: &GameObjectFilter,
) -> Vec<Candidate> {
    let name = name_of(w, action);
    let found = world_host(w, host, action).candidates(filter);
    found.into_iter().map(|e| Candidate::new(e, name.clone())).collect()
}

/// (WorldResolvedObjectsHost:66)
pub fn host_candidates_in_cone(
    w: &mut BattleWorld,
    host: EntityRef,
    action: ActionRef,
    filter: &GameObjectFilter,
    cone: &ConeShape,
) -> Vec<Candidate> {
    let name = name_of(w, action);
    let found = world_host(w, host, action).candidates_cone(filter, cone);
    found.into_iter().map(|e| Candidate::new(e, name.clone())).collect()
}

pub fn host_x(w: &mut BattleWorld, host: EntityRef, action: ActionRef) -> i32 {
    world_host(w, host, action).x()
}

pub fn host_y(w: &mut BattleWorld, host: EntityRef, action: ActionRef) -> i32 {
    world_host(w, host, action).y()
}

pub fn host_schedule(
    w: &mut BattleWorld,
    host: EntityRef,
    me: ActionRef,
    target: &Candidate,
    action: &str,
    cause: Option<EntityRef>,
    context: Option<ContextRef>,
) {
    world_host(w, host, me).schedule(target.entity, action, cause, context);
}

pub fn host_schedule_on_owner(
    w: &mut BattleWorld,
    host: EntityRef,
    me: ActionRef,
    action: &str,
    cause: Option<EntityRef>,
    context: Option<ContextRef>,
) {
    world_host(w, host, me).schedule_on_owner(action, cause, context);
}

