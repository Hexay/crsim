//! The replay run under the v1 schema: the exact horizon's observations, or what made
//! the run unsupported (a refused input, or an in-step refusal "the run") or invalid.

use std::any::Any;
use std::sync::Arc;

use serde_json::Value;

use crsim_core::battle::data::failure::Failure;
use crsim_core::battle::replay::best_of_run::BestOfRun;
use crsim_core::battle::replay::replay_battle;
use crsim_core::battle::replay::scenario_plan::ScenarioPlan;
use crsim_core::battle::replay::replay_scenario::ReplayScenario;
use crsim_core::battle::replay::scenario_shape::ScenarioShape;
use crsim_core::battle::replay::scenario_error::ScenarioError;
use crsim_tables::Refusal;
use crsim_tables::battle::data::game_tables::GameTables;
use crsim_tables::jnode::JNode;

use crate::best_of::{self, Stop};
use crate::sink::sorted_line;
use crate::smoke;

pub enum Run {
    Completed(Vec<u8>),
    Unsupported { feature: String, input: String },
    Invalid(String),
}

const THE_RUN: &str = "the run";

pub fn run_in_process(scenario: &[u8], ticks: i32, tables: &Arc<GameTables>, shape: ScenarioShape) -> Run {
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        simulate(scenario, ticks, tables, shape)
    }));
    caught.unwrap_or_else(|payload| match payload.downcast::<Refusal>() {
        Ok(refusal) => unsupported(refusal.message(), THE_RUN),
        Err(payload) => Run::Invalid(format!("panicked: {}", panic_text(&payload))),
    })
}

fn simulate(bytes: &[u8], ticks: i32, tables: &Arc<GameTables>, shape: ScenarioShape) -> Run {
    let scenario: Value = match serde_json::from_slice(bytes) {
        Ok(v) => v,
        Err(e) => return Run::Invalid(format!("the scenario does not read: {e}")),
    };
    let plan = match ReplayScenario::new(tables, shape).translate(JNode::new(&scenario)) {
        Ok(plan) => plan,
        Err(ScenarioError::Unsupported(e)) => return unsupported(&e.feature, &e.input),
        Err(ScenarioError::Failure(f)) => return failed(f),
    };
    if plan.best_of.is_some() {
        return simulate_best_of(&plan, ticks, tables);
    }
    let mut battle = match replay_battle::build(tables, &plan) {
        Ok(battle) => battle,
        Err(f) => return failed(f),
    };
    // Natives play crafted commands as libg does: see smoke_run.rs.
    battle.world.augment_plays_checked = false;
    let mut trace = Vec::new();
    if let Err(e) = write(&mut trace, smoke::observe(&battle), 0) {
        return Run::Invalid(e);
    }
    let (mut executed, mut checked) = (0, 0);
    while executed < ticks {
        battle.step();
        executed += 1;
        checked = match replay_battle::check_items(&battle, &plan, checked) {
            Ok(checked) => checked,
            Err(e) => return unsupported(&e.feature, &e.input),
        };
        if let Err(e) = write(&mut trace, smoke::observe(&battle), executed) {
            return Run::Invalid(e);
        }
    }
    Run::Completed(trace)
}

/// A best-of match's frames 0 to `ticks` (crate::best_of).
fn simulate_best_of(plan: &ScenarioPlan, ticks: i32, tables: &Arc<GameTables>) -> Run {
    let mut run = match BestOfRun::new(tables, plan, false) {
        Ok(run) => run,
        Err(e) => return scenario_failed(e),
    };
    let (mut trace, mut written) = (Vec::new(), 0);
    let result = best_of::frames(&mut run, i32::MAX, ticks, |run, frame| {
        written += 1;
        write(&mut trace, best_of::observe(run, frame), frame)
    });
    match result {
        Ok(_) if written == ticks + 1 => Run::Completed(trace),
        Ok(_) => Run::Invalid(format!(
            "IllegalState: observation {written} is past the match's end: the battle has \
             stopped stepping"
        )),
        Err(Stop::Scenario(e)) => scenario_failed(e),
        Err(Stop::Text(e)) => Run::Invalid(e),
    }
}

fn scenario_failed(error: ScenarioError) -> Run {
    match error {
        ScenarioError::Unsupported(e) => unsupported(&e.feature, &e.input),
        ScenarioError::Failure(f) => failed(f),
    }
}

fn write(trace: &mut Vec<u8>, observation: Value, number: i32) -> Result<(), String> {
    let tick = observation.get("tick").and_then(Value::as_i64).unwrap_or(0);
    if tick != i64::from(number) {
        return Err(format!(
            "IllegalState: observation {number} is of tick {tick}: the battle \
             has stopped stepping"
        ));
    }
    trace.extend_from_slice(sorted_line(observation).as_bytes());
    trace.push(b'\n');
    Ok(())
}

fn unsupported(feature: &str, input: &str) -> Run {
    Run::Unsupported { feature: feature.to_owned(), input: input.to_owned() }
}

/// An unsupported failure is unsupported "the run"; any other is invalid with its kind
/// and message (the expectations' format).
fn failed(failure: Failure) -> Run {
    match failure {
        Failure::Unsupported(refusal) => unsupported(refusal.message(), THE_RUN),
        other => Run::Invalid(other.to_string()),
    }
}

fn panic_text(payload: &Box<dyn Any + Send>) -> String {
    if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_owned()
    } else {
        "a panic without a message".to_owned()
    }
}
