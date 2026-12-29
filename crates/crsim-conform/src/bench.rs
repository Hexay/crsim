//! crsim-bench's measurements: the tick benchmark's op (build the case's battle, step it to its
//! horizon or the match end, observe nothing, draw log off) over the corpus, and fork cost.

pub mod build;
pub mod fork;
pub mod forkmap;
pub mod mem;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crsim_core::battle::replay::scenario_shape::ScenarioShape;
use crsim_core::battle::unit::standard1v1_battle::Standard1v1Battle;
use crsim_tables::battle::data::game_tables::GameTables;
use serde_json::Value;

use crate::smoke_run::build;

const _: fn() = || {
    fn forks_cross_threads<T: Send>() {}
    forks_cross_threads::<Standard1v1Battle>();
};

pub struct Case {
    pub group: String,
    pub id: String,
    pub ticks: i32,
    pub scenario: Value,
}

/// The corpus's cases in manifest order, `groups` among `refs` and `gen`.
pub fn cases(corpus: &Path, groups: &[&str]) -> Result<Vec<Case>, String> {
    let mut out = Vec::new();
    for group in groups {
        let manifest = read_json(&corpus.join(group).join(format!("manifest-{group}.json")))?;
        for entry in manifest["cases"].as_array().ok_or("manifest without cases")? {
            let id = entry["id"].as_str().ok_or("case without id")?.to_owned();
            let ticks = entry["ticks"].as_i64().ok_or("case without ticks")? as i32;
            let scenario = read_json(&corpus.join(group).join(&id).join("scenario.json"))?;
            out.push(Case { group: (*group).to_owned(), id, ticks, scenario });
        }
    }
    Ok(out)
}

fn read_json(path: &PathBuf) -> Result<Value, String> {
    let raw = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_slice(&raw).map_err(|e| format!("{}: {e}", path.display()))
}

/// A case's battle with its commands queued and the draw log off.
pub fn battle(case: &Case, tables: &Arc<GameTables>) -> Result<Standard1v1Battle, String> {
    let (mut battle, _) = build(&case.scenario, tables, ScenarioShape::Replay, false)?;
    battle.world.random.stop_draws();
    Ok(battle)
}

#[derive(Clone, Copy, Default)]
pub struct Timed {
    pub steps: u64,
    pub time: Duration,
}

impl Timed {
    pub fn add(&mut self, other: Timed) {
        self.steps += other.steps;
        self.time += other.time;
    }

    pub fn rate(&self) -> f64 {
        self.steps as f64 / self.time.as_secs_f64().max(1e-9)
    }
}

/// Steps the case to its horizon or the match end; only the steps are timed.
pub fn run_case(case: &Case, tables: &Arc<GameTables>) -> Result<Timed, String> {
    let mut battle = battle(case, tables)?;
    let start = Instant::now();
    let mut steps = 0;
    while steps < case.ticks as u64 && !battle.is_over() {
        battle.step();
        steps += 1;
    }
    Ok(Timed { steps, time: start.elapsed() })
}

/// Per group, every case once on this thread.
pub fn single(cases: &[Case], tables: &Arc<GameTables>) -> Result<Vec<(String, Timed)>, String> {
    let mut groups: Vec<(String, Timed)> = Vec::new();
    for case in cases {
        let timed = run_case(case, tables).map_err(|e| format!("{}: {e}", case.id))?;
        match groups.iter_mut().find(|(g, _)| *g == case.group) {
            Some((_, total)) => total.add(timed),
            None => groups.push((case.group.clone(), timed)),
        }
    }
    Ok(groups)
}

/// `threads` threads, each cycling through the cases (from its own offset) until `window` has
/// passed; the sum of the threads' step rates and each thread's own.
pub fn parallel(
    cases: &[Case],
    tables: &Arc<GameTables>,
    threads: usize,
    window: Duration,
) -> Result<Vec<Timed>, String> {
    let deadline = Instant::now() + window;
    std::thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|t| {
                scope.spawn(move || {
                    let mut total = Timed::default();
                    let mut i = t * cases.len() / threads.max(1);
                    while Instant::now() < deadline {
                        total.add(run_case(&cases[i % cases.len()], tables)?);
                        i += 1;
                    }
                    Ok(total)
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().expect("bench thread")).collect()
    })
}
