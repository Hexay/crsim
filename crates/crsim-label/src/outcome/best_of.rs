//! A best-of match's outcome: libg's driver (`BestOfRun`) over every round, counted in replay steps, which is
//! what a best-of replay's `endTick` counts (pick phases included, so no draft steps). The winner, crowns and
//! end kind are the last round's.

use std::sync::Arc;

use crsim_core::battle::replay::best_of_run::{BestOfRun, Driven};
use crsim_core::battle::replay::scenario_plan::ScenarioPlan;
use crsim_tables::battle::data::game_tables::GameTables;

use super::{End, PAST_END, Stop};
use crate::digest;

pub(super) fn run(plan: &ScenarioPlan, tables: &Arc<GameTables>, end_tick: i32) -> Result<End, Stop> {
    let refused = |m: String| Stop::Refused(m);
    let mut run = BestOfRun::new(tables, plan, false).map_err(|e| refused(e.into_refusal().message().to_owned()))?;
    let mut timeline = vec![digest::short(&run.battle)];
    loop {
        if run.steps() >= end_tick + PAST_END {
            return Ok(End::no_end(run.steps(), 0));
        }
        let before = run.steps();
        if let Driven::Over = run.drive().map_err(|e| refused(e.into_refusal().message().to_owned()))? {
            return Ok(End::completed(&mut run.battle, before, 0, timeline));
        }
        if run.steps() != before && run.steps() % digest::EVERY == 0 {
            timeline.push(digest::short(&run.battle));
        }
    }
}
