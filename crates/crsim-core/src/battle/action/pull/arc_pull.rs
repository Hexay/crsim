//! ActionArcPullToPosition with DestinationMode Frozen and a Ring LandingSpread: its object, the
//! k-th of the N its TargetListKey lists, goes to its ring slot round (X, Y) over TimeExpression
//! (`landing.rs`); the run is `arc_pull_run.rs`.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::functions::IntSupplier;
use crate::battle::action::pull::arc_pull_run;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "ArcPull$Columns", rename_all = "camelCase")]
pub struct ArcPullColumns {
    pub x: IntSupplier,
    pub y: IntSupplier,
    pub time_ms: IntSupplier,
    pub spread_radius: IntSupplier,
    /// None: 17.456's lone pull of the holder, to (X, Y) read on its live instigator.
    pub list_key: Option<i32>,
    pub on_pull_start: Option<String>,
    pub on_landing: Option<String>,
    pub avoid_water: bool,
    pub avoid_blocked: bool,
    /// The arc's height is not in the observations; BKP1-4 match without it.
    pub peak_height: i32,
    pub peak_height_cap: i32,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "ArcPull", rename_all = "camelCase")]
pub struct ArcPull {
    pub row: ActionRow,
    pub columns: ArcPullColumns,
}

impl ArcPull {
    pub fn new(row: ActionRow, columns: ArcPullColumns) -> Self {
        ArcPull { row, columns }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        holder: EntityRef,
        instigator: Option<EntityRef>,
        context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let unit = action_holder::owner(w, holder).expect("an arc pull runs on an owner");
        arc_pull_run::start(w, me, self, unit, instigator, context)
    }
}
