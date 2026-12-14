//! A best-of match for the smoke and the suite (crsim_core `best_of_run`): one observation per native trace
//! frame, its tick the frame's index, the end in replay steps (pick steps included).

use std::sync::Arc;

use serde_json::{Value, json};

use crsim_core::battle::replay::best_of_run::{BestOfRun, Driven};
use crsim_core::battle::replay::scenario_plan::ScenarioPlan;
use crsim_core::battle::replay::scenario_error::ScenarioError;
use crsim_tables::battle::data::game_tables::GameTables;

use crate::sink::Sink;
use crate::smoke;

/// The run's frames: `on_frame(run, frame)` for each, until the match is over (Ok(true)) or `max_steps` replay
/// steps have run, or `max_frames` frames (Ok(false)).
pub fn frames(
    run: &mut BestOfRun,
    max_steps: i32,
    max_frames: i32,
    mut on_frame: impl FnMut(&mut BestOfRun, i32) -> Result<(), String>,
) -> Result<bool, Stop> {
    let mut frame = 0;
    on_frame(run, frame).map_err(Stop::Text)?;
    while run.steps() < max_steps && frame < max_frames {
        match run.drive().map_err(Stop::Scenario)? {
            Driven::Over => return Ok(true),
            Driven::Frames(n) => {
                for _ in 0..n.min((max_frames - frame) as u32) {
                    frame += 1;
                    on_frame(run, frame).map_err(Stop::Text)?;
                }
            }
        }
    }
    Ok(false)
}

pub enum Stop {
    Scenario(ScenarioError),
    Text(String),
}

/// The frame's observation: the round's arena, at the frame's index.
pub fn observe(run: &BestOfRun, frame: i32) -> Value {
    let mut observation = smoke::observe(&run.battle);
    observation["tick"] = json!(frame);
    observation
}

/// The smoke's run (smoke_run.rs): observations and the rng stream; the end is "tick T after N steps", T the
/// replay steps the match ran.
pub fn smoke(plan: &ScenarioPlan, tables: &Arc<GameTables>, ticks: i32, rng: bool, sink: &mut Sink) -> Result<Value, String> {
    let mut run = BestOfRun::new(tables, plan, true).map_err(|e| format!("refused: {}", e.into_refusal().message()))?;
    let mut draws = 0;
    let over = frames(&mut run, ticks, i32::MAX, |run, frame| {
        sink.observation(observe(run, frame)).map_err(|e| e.to_string())?;
        let drawn = run.battle.world.random.drain_draws();
        draws += drawn.len();
        if rng {
            sink.stream("rng", frame, "draws", smoke::draws(&drawn)).map_err(|e| e.to_string())?;
        }
        Ok(())
    });
    match over {
        Ok(true) => Err(format!("tick {} after {} steps, best-of", run.steps(), sink.observation_count() - 1)),
        Ok(false) => {
            let ladder = run.battle.ladder().expect("a match");
            Ok(json!({
                "status": "completed",
                "executed_ticks": run.steps(),
                "observations": sink.observation_count(),
                "trace_sha256": sink.observation_sha256(),
                "draws": draws,
                "events": 0,
                "stopped": ladder.is_ended(),
                "winner": ladder.winner(),
            }))
        }
        Err(Stop::Scenario(e)) => Err(format!("refused: {}", e.into_refusal().message())),
        Err(Stop::Text(e)) => Err(e),
    }
}
