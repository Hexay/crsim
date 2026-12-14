//! The reference suite: each recorded reference battle of one content version run through
//! crsim and judged byte for byte against its native trace, one outcome per case.
//! Split: suite/simulate.rs the replay run; suite/compare.rs the trace judgement;
//! suite/expectations.rs the expectations file.

mod compare;
mod expectations;
mod simulate;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

use crsim_core::battle::replay::scenario_shape::ScenarioShape;
use crsim_tables::battle::data::game_tables::GameTables;

pub use expectations::{compact, write_expectations};

pub const SCHEMA_V1: &str = "crsim.native-battle-smoke.v1";
pub const SCHEMA_V2: &str = "crsim.native-battle-smoke.v2";

/// One case of a corpus.
pub struct Case {
    pub corpus: String,
    pub id: String,
    pub reference: PathBuf,
    pub scenario_sha256: String,
    pub ticks: i64,
    pub schema: Option<String>,
    pub shape: ScenarioShape,
}

impl Case {
    pub fn key(&self) -> String {
        format!("{}/{}", self.corpus, self.id)
    }
}

pub struct References {
    pub version: String,
    pub content_sha: String,
    pub cases: Vec<Case>,
}

/// A case's outcome as the expectations file holds it, fields in the file's order.
pub type Outcome = Map<String, Value>;

fn read_json(path: &Path) -> Result<Value, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", path.display()))
}

/// Lists the cases of a references folder; every corpus must name the same content.
pub fn load(folder: &Path) -> Result<References, String> {
    let corpora = folder.join("corpora");
    let mut listings: Vec<PathBuf> = std::fs::read_dir(&corpora)
        .map_err(|e| format!("{}: {e}", corpora.display()))?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    listings.sort();
    if listings.is_empty() {
        return Err(format!("no corpora in {}", folder.display()));
    }
    let mut found: Option<(String, String)> = None;
    let mut cases = Vec::new();
    for listing in listings {
        let corpus = read_json(&listing)?;
        let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
        let content = (text(&corpus, "content_version"), text(&corpus, "content_sha"));
        match &found {
            None => found = Some(content),
            Some(first) if *first != content => {
                return Err(format!("{} is of another content", listing.display()));
            }
            Some(_) => {}
        }
        let name = text(&corpus, "corpus");
        let schema = corpus.get("schema").and_then(Value::as_str).map(str::to_owned);
        let shape = match corpus.get("scenario_shape").and_then(Value::as_str) {
            Some(id) => ScenarioShape::of(id).map_err(|e| e.message().to_owned())?,
            None => ScenarioShape::Replay,
        };
        for entry in corpus.get("cases").and_then(Value::as_array).into_iter().flatten() {
            cases.push(Case {
                corpus: name.clone(),
                id: text(entry, "id"),
                reference: folder.join(text(entry, "reference")),
                scenario_sha256: text(entry, "scenario_sha256"),
                ticks: entry.get("ticks").and_then(Value::as_i64).unwrap_or(0),
                schema: schema.clone(),
                shape,
            });
        }
    }
    let (version, content_sha) = found.expect("one corpus at least");
    Ok(References { version, content_sha, cases })
}

pub fn check_content(references: &References, tables: &GameTables) -> Result<(), String> {
    if references.version != tables.version() || references.content_sha != tables.content_sha() {
        return Err(format!(
            "the game tables are of content {} / {}, the references of {} / {}",
            tables.version(),
            tables.content_sha(),
            references.version,
            references.content_sha
        ));
    }
    Ok(())
}

/// Runs the cases on `threads` threads; results in the cases' order.
pub fn run_all(cases: &[Case], tables: &Arc<GameTables>, threads: usize) -> Vec<(String, Outcome)> {
    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<Option<Outcome>>> = Mutex::new(vec![None; cases.len()]);
    std::thread::scope(|scope| {
        for _ in 0..threads.max(1) {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(case) = cases.get(i) else { break };
                    let outcome = run(case, tables);
                    results.lock().expect("results")[i] = Some(outcome);
                }
            });
        }
    });
    let results = results.into_inner().expect("results");
    cases.iter().zip(results).map(|(c, o)| (c.key(), o.expect("every case ran"))).collect()
}

/// One case's outcome; a reference that cannot be read is invalid.
pub fn run(case: &Case, tables: &Arc<GameTables>) -> Outcome {
    outcome(case, tables).unwrap_or_else(|e| invalid(format!("the reference battle cannot be read: {e}")))
}

fn outcome(case: &Case, tables: &Arc<GameTables>) -> Result<Outcome, String> {
    let reference = read_json(&case.reference.join("reference.json"))?;
    let scenario_path = case.reference.join("scenario.json");
    let scenario = std::fs::read(&scenario_path).map_err(|e| format!("{}: {e}", scenario_path.display()))?;
    let trace = compare::read_trace(&case.reference)?;
    let scenario_sha = sha256_hex(&scenario);
    if scenario_sha != case.scenario_sha256
        || Some(scenario_sha.as_str()) != reference.get("scenario_sha256").and_then(Value::as_str)
        || reference.get("ticks").and_then(Value::as_i64).unwrap_or(-1) != case.ticks
    {
        return Ok(invalid("the reference is not of the corpus case (scenario or horizon differs)"));
    }
    let schema = reference.get("schema").and_then(Value::as_str).unwrap_or("");
    if let Some(declared) = &case.schema
        && declared != schema
    {
        return Ok(invalid(format!("the reference is not of the corpus schema {declared}")));
    }
    if schema == SCHEMA_V2 {
        return Ok(invalid(format!("crsim writes no stop predicate: the schema {SCHEMA_V2}")));
    }
    if schema != SCHEMA_V1 {
        return Ok(invalid(format!("an unsupported smoke schema: {schema}")));
    }
    let ticks = i32::try_from(case.ticks).map_err(|e| e.to_string())?;
    Ok(match simulate::run_in_process(&scenario, ticks, tables, case.shape) {
        simulate::Run::Completed(run_trace) => compare::compare(&reference, &trace, &run_trace),
        simulate::Run::Unsupported { feature, input } => {
            let mut result = Outcome::new();
            result.insert("outcome".into(), "unsupported".into());
            result.insert("feature".into(), feature.into());
            result.insert("input".into(), input.into());
            result
        }
        simulate::Run::Invalid(error) => invalid(error),
    })
}

pub fn invalid(error: impl Into<String>) -> Outcome {
    let mut result = Outcome::new();
    result.insert("outcome".into(), "invalid".into());
    result.insert("error".into(), Value::String(error.into()));
    result
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}
