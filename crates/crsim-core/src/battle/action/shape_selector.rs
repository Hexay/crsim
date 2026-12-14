//! A selector that scores the objects in a circle and schedules its actions on the best ones.
//! Its run steps the due ticks; its host is shape_selector_host.
//! Split: shape_selector/run.rs holds the run.

mod run;

pub use run::ShapeSelectorRun;

use std::sync::Arc;

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_owner;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::action_run::Run;
use crate::battle::action::shape_selector_host as host_fns;
use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

pub const HIGHEST_CURRENT_HP: i32 = 0;
pub const HIGHEST_CURRENT_HP_INCLUDE_SHIELDS: i32 = 2;
pub const CLOSEST: i32 = 4;
const STEP_MS: i32 = 50;

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "ShapeSelector$Columns",
    rename_all = "camelCase"
)]
pub struct Columns {
    pub once_per_target: bool,
    pub target_selection_mode: i32,
    pub target_filter: Arc<GameObjectFilter>,
    pub shape_radius: i32,
    pub check_origin: bool,
    pub delays_ms: Vec<i32>,
    pub actions: Vec<String>,
    pub wait_for_target: bool,
    pub pause_tags: i64,
    pub action_on_self_left: Option<String>,
    pub action_on_self_right: Option<String>,
    pub action_on_self: Option<String>,
    pub parent_as_instigator_for_self_actions: bool,
    pub on_finished_action: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "ShapeSelector", rename_all = "camelCase")]
pub struct ShapeSelector {
    pub row: ActionRow,
    pub columns: Columns,
}

impl ShapeSelector {
    pub fn new(row: ActionRow, columns: Columns) -> Self {
        ShapeSelector { row, columns }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        holder: EntityRef,
        _instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let owner = action_holder::owner(w, holder).expect("a shape selector runs on an owner");
        let host = action_owner::shape_selector_host(w, owner);
        let mut run = ShapeSelectorRun::new(host, holder);
        let start = host_fns::tick(w, host);
        for &delay in &self.columns.delays_ms {
            run.due.push(start + delay / STEP_MS);
        }
        let phase = action_holder::pass_phase(w, holder);
        let due = run.due.clone();
        host_fns::selector_started(w, host, me, phase, &due);
        Some(ActionInstance::new(w, me, Run::ShapeSelectorRun(Box::new(run))))
    }
}

/// `ShapeSelector.Step`: one step as the observers hear it; pairs as `[i32; 2]`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Step {
    pub found: Vec<i32>,
    pub scores: Vec<[i32; 2]>,
    pub chosen: Vec<[i32; 2]>,
    pub none: Vec<i32>,
    pub empty: bool,
    pub finished: bool,
    pub due_before: Vec<i32>,
    pub hit_before: Vec<i32>,
    pub hit: Vec<i32>,
}
