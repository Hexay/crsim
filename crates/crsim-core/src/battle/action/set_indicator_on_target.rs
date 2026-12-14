//! A mark: its resolver's filter and strategies, its two actions, its two tag masks, its pause,
//! its search delay and its pinned point, and the run that searches and keeps its target.
//! `Host` is the `host_*` fns over the host's handle (a character); `Candidate` is its one
//! implementor, MarkCandidate.
//! Split: set_indicator_on_target/search.rs holds the run's search and ties.

mod search;

use std::sync::Arc;

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::action_instance::{self as instance, ActionInstance};
use crate::battle::action::action_owner;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::action_run::Run;
use crate::battle::action::battle_action::{Action, ActionId, ActionTree};
use crate::battle::action::functions::IntSupplier;
use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_entity as ch;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state;

pub const LOWEST_MAX_HP: &str = "RESOLVER_STRATEGY_LOWEST_MAX_HP";
pub const FURTHEST_TARGET: &str = "RESOLVER_STRATEGY_FURTHEST_TARGET";
const STEP_MS: i32 = 50;

/// Its one implementor MarkCandidate answers its
/// methods (`id`, `row_name`, `x`, ..., `holder`).
pub type Candidate = crate::battle::unit::mark_candidate::MarkCandidate;

pub fn host_candidates(
    w: &mut BattleWorld,
    host: EntityRef,
    action: ActionRef,
    filter: &GameObjectFilter,
) -> Vec<Candidate> {
    ch::mark_candidates(w, host, action, filter)
}

pub fn host_x(w: &BattleWorld, host: EntityRef) -> i32 {
    ch::mark_x(w, host)
}

pub fn host_y(w: &BattleWorld, host: EntityRef) -> i32 {
    ch::mark_y(w, host)
}

pub fn host_ability_cooldown_ms(w: &mut BattleWorld, host: EntityRef) -> i32 {
    ch::mark_ability_cooldown_ms(w, host)
}

pub fn host_state(w: &BattleWorld, host: EntityRef) -> i32 {
    ch::mark_state(w, host)
}

pub fn host_ability_pending(w: &BattleWorld, host: EntityRef) -> bool {
    ch::mark_ability_pending(w, host)
}

pub fn host_ability_warning_countdown(w: &BattleWorld, host: EntityRef) -> i32 {
    ch::mark_ability_warning_countdown(w, host)
}

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "SetIndicatorOnTarget$Columns",
    rename_all = "camelCase"
)]
pub struct SetIndicatorOnTargetColumns {
    pub resolver: String,
    pub filter: Arc<GameObjectFilter>,
    pub strategies: Vec<String>,
    pub on_pick_new_target: Option<ActionId>,
    pub on_target_died: Option<ActionId>,
    pub tags_without_target: i64,
    pub tags_with_target: i64,
    pub pause_if_in_cooldown: bool,
    pub delay_before_search_ms: i32,
    pub pinned_active: Option<IntSupplier>,
    pub pinned_x: Option<IntSupplier>,
    pub pinned_y: Option<IntSupplier>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "SetIndicatorOnTarget",
    rename_all = "camelCase"
)]
pub struct SetIndicatorOnTarget {
    pub row: ActionRow,
    pub columns: SetIndicatorOnTargetColumns,
}

impl SetIndicatorOnTarget {
    pub fn new(row: ActionRow, columns: SetIndicatorOnTargetColumns) -> Self {
        SetIndicatorOnTarget { row, columns }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        holder: EntityRef,
        _instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let owner = action_holder::owner(w, holder).expect("a mark runs on an owner");
        let host = action_owner::mark_host(w, owner, me);
        let run = SetIndicatorOnTargetRun::new(holder, host);
        Some(ActionInstance::new(w, me, Run::SetIndicatorOnTargetRun(Box::new(run))))
    }
}

/// `mark` is the instance's action.
#[derive(Clone, Debug, Default)]
pub struct SetIndicatorOnTargetRun {
    pub holder: EntityRef,
    /// The Host (`host_*` fns).
    pub host: EntityRef,
    pub counter_ms: i32,
    pub target: Option<Candidate>,
    pub pinned: bool,
    pub pinned_x: i32,
    pub pinned_y: i32,
}

/// The run's mark: its action (for its sibling actions) and the tree that holds the row.
fn mark_tree(w: &mut BattleWorld, holder: EntityRef, serial: u32) -> (ActionRef, Arc<ActionTree>) {
    let action = instance::action(w, holder, serial);
    (action, w.tree(action.tree))
}

fn mark(tree: &ActionTree, action: ActionRef) -> &SetIndicatorOnTarget {
    let Action::SetIndicatorOnTarget(mark) = tree.get(tree.resolve(action.id)) else {
        unreachable!("a SetIndicatorOnTarget run's action is a SetIndicatorOnTarget")
    };
    mark
}

impl SetIndicatorOnTargetRun {
    pub fn new(holder: EntityRef, host: EntityRef) -> Self {
        SetIndicatorOnTargetRun { holder, host, counter_ms: -1, ..Default::default() }
    }

    pub fn target(&self) -> Option<&Candidate> {
        self.target.as_ref()
    }

    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let (action, tree) = mark_tree(w, holder, serial);
        let columns = &mark(&tree, action).columns;
        let previous = match &self.target {
            None => -1,
            Some(t) => t.id(w),
        };
        // The pin, cleared and then asked each step, with the run's context, by a run that has one.
        self.pinned = false;
        if let Some(active) = &columns.pinned_active
            && instance::context(w, holder, serial).is_some()
            && active.get_as_int(w) != 0
        {
            self.pinned = true;
            self.pinned_x = columns.pinned_x.as_ref().map_or(0, |x| x.get_as_int(w));
            self.pinned_y = columns.pinned_y.as_ref().map_or(0, |y| y.get_as_int(w));
        }
        let paused = columns.pause_if_in_cooldown
            && !host_ability_pending(w, self.host)
            && host_ability_cooldown_ms(w, self.host) >= 1
            && !(host_state(w, self.host) == grid_entity_state::CASTING
                && host_ability_warning_countdown(w, self.host) >= 1);
        if self.target.is_none()
            && !self.pinned
            && !paused
            && (self.counter_ms == -1 || self.counter_ms >= columns.delay_before_search_ms)
        {
            self.target = self.search(w, holder, serial, columns);
        }
        let Some(target) = self.target.clone() else {
            instance::add_tags(w, holder, serial, columns.tags_without_target);
            instance::clear_tags(w, holder, serial, columns.tags_with_target);
            self.counter_ms += STEP_MS;
            return;
        };
        instance::add_tags(w, holder, serial, columns.tags_with_target);
        instance::clear_tags(w, holder, serial, columns.tags_without_target);
        if target.id(w) != previous {
            if let Some(pick) = columns.on_pick_new_target {
                let cause = target.holder(w);
                let run_holder = self.holder;
                self.listed_while(w, holder, serial, |w| {
                    action_holder::schedule_caused(
                        w,
                        run_holder,
                        action.sibling(pick),
                        OWN_DELAY,
                        false,
                        Some(cause),
                    );
                });
                self.counter_ms = 0;
                // The action may have dropped the target (its leave notice): then the step counts.
                if self.target.is_none() {
                    self.counter_ms += STEP_MS;
                }
            } else {
                self.counter_ms = 0;
            }
        }
    }

    /// Runs `f` with a copy of this run back in its instance, so a notice `f` raises (the leave
    /// notice of a scheduled action) reaches it as a listed run, then takes the copy back.
    fn listed_while(
        &mut self,
        w: &mut BattleWorld,
        holder: EntityRef,
        serial: u32,
        f: impl FnOnce(&mut BattleWorld),
    ) {
        instance::put_run(w, holder, serial, Run::SetIndicatorOnTargetRun(Box::new(self.clone())));
        f(w);
        if let Some(Run::SetIndicatorOnTargetRun(back)) = instance::take_run(w, holder, serial) {
            *self = *back;
        }
    }

    pub fn object_left(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32, left_id: i32) {
        match &self.target {
            Some(t) if t.id(w) == left_id => {}
            _ => return,
        }
        let (action, tree) = mark_tree(w, holder, serial);
        if let Some(died) = mark(&tree, action).columns.on_target_died {
            action_holder::schedule_caused(
                w,
                self.holder,
                action.sibling(died),
                OWN_DELAY,
                false,
                Some(self.holder),
            );
        }
        self.target = None;
    }
}
