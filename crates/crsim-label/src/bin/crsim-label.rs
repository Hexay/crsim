//! crsim-label label --tables DIR --out DIR [--decision-ticks 5] [--mask-version 2] [--jobs 4] [--vocab tables|net]
//!                   [--format 1|2] REPLAY_OR_DIR...
//!   each replay's rows to OUT/<id>.lbl.zst (container.rs, --format: 1 dense, 2 ragged) with OUT/metadata.json,
//!   and its crsim-outcome line (outcome.rs) to OUT/outcomes.jsonl; ids with both already there are skipped.
//!   --vocab net: row and buff ids in the pinned net vocabulary (crsim_env::net_vocab), as the metadata says.
//! crsim-label ref --tables DIR --pins PINS.json [--beyond B.json | --write-beyond B.json] [--native E.json,...]
//!                 [--jobs 4] [--out DIR] SET_DIR...
//!   the ref-label gate: each pinned case of SET_DIR/battles/*/scenario.json labelled and checked against the
//!   reference labeller's pinned labels ("beyond" in pins.rs); --out keeps a changed case's rows for a diff.
//!   Exit 1 on any change.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Instant;

use serde_json::{Value, json};

use crsim_env::config::EnvConfig;
use crsim_env::fault;
use crsim_env::ladder::Shared;
use crsim_env::net_vocab::NetVocab;
use crsim_label::container::{self, Format};
use crsim_label::files::{done_ids, pool, read_replay, replay_files, replay_id};
use crsim_label::labeller::{label, label_and_end_into};
use crsim_label::labels::Labels;
use crsim_label::outcome;
use crsim_label::pins::{self, Verdict};
use crsim_tables::battle::data::game_tables::GameTables;

#[global_allocator]
static ALLOC: mimalloc::MiMalloc = mimalloc::MiMalloc;

thread_local! {
    /// A worker's rows, reused replay after replay so the buffers are allocated and faulted in once.
    static LABELS: std::cell::RefCell<Labels> = std::cell::RefCell::new(Labels::default());
}

const USAGE: &str = "usage: crsim-label label|ref --tables DIR [--out DIR] [--pins F] [--decision-ticks N] \
                     [--mask-version N] [--jobs N] [--format 1|2] INPUT...";
const OUTCOMES: &str = "outcomes.jsonl";

struct Args {
    command: String,
    options: BTreeMap<String, String>,
    inputs: Vec<PathBuf>,
}

fn args() -> Result<Args, String> {
    let mut all = std::env::args().skip(1);
    let command = all.next().ok_or(USAGE)?;
    let (mut options, mut inputs) = (BTreeMap::new(), Vec::new());
    while let Some(arg) = all.next() {
        match arg.strip_prefix("--") {
            Some(flag) => {
                options.insert(flag.to_owned(), all.next().ok_or_else(|| format!("--{flag} needs a value"))?);
            }
            None => inputs.push(PathBuf::from(arg)),
        }
    }
    Ok(Args { command, options, inputs })
}

fn shared(a: &Args, decision_ticks: i32) -> Result<Arc<Shared>, String> {
    let tables = Arc::new(GameTables::load(&PathBuf::from(a.options.get("tables").ok_or(USAGE)?)).map_err(|e| format!("{e:?}"))?);
    let mut config = EnvConfig::default().with_decision_ticks(decision_ticks).without_fault_bundles();
    if let Some(v) = a.options.get("mask-version") {
        config = config.with_mask_version(v.parse().map_err(|_| "--mask-version is a number")?);
    }
    Shared::new(tables, config)
}

fn number(a: &Args, key: &str, default: i32) -> Result<i32, String> {
    a.options.get(key).map_or(Ok(default), |v| v.parse().map_err(|_| format!("--{key} is a number")))
}

fn label_files(a: &Args) -> Result<Value, String> {
    let shared = shared(a, number(a, "decision-ticks", 5)?)?;
    let out = PathBuf::from(a.options.get("out").ok_or(USAGE)?);
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let mut metadata = crsim_env::vector::meta::metadata(Some(&shared.config), Some(&shared.vocabulary));
    let net = match a.options.get("vocab").map(String::as_str) {
        None | Some("tables") => None,
        Some("net") => {
            let net = NetVocab::pinned();
            metadata.insert("vocabulary".to_owned(), net.vocabulary_json(&shared.vocabulary));
            Some(net.map_lenient(&shared.vocabulary))
        }
        Some(other) => return Err(format!("--vocab tables|net, not {other}")),
    };
    std::fs::write(out.join("metadata.json"), Value::Object(metadata).to_string() + "\n").map_err(|e| e.to_string())?;
    let format = a.options.get("format").map_or(Ok(Format::Dense), |v| Format::parse(v))?;
    let outcomes_path = out.join(OUTCOMES);
    let outcomes = done_ids(&outcomes_path);
    let todo: Vec<PathBuf> = replay_files(&a.inputs)?
        .into_iter()
        .filter(|p| {
            let id = replay_id(p);
            !(outcomes.contains(&id) && out.join(format!("{id}.lbl.zst")).exists())
        })
        .collect();
    let mut sink = std::fs::OpenOptions::new().create(true).append(true).open(&outcomes_path).map_err(|e| e.to_string())?;
    let jobs = number(a, "jobs", 4)? as usize;
    let (start, mut replays, mut rows, mut refused, mut failed) = (Instant::now(), 0, 0, 0, 0);
    let mut unwritten = None;
    pool(
        &todo,
        jobs,
        |path| {
            let id = replay_id(path);
            let replay = read_replay(path)?;
            LABELS.with_borrow_mut(|labels| {
                let end = label_and_end_into(&shared, &replay, labels);
                let line = outcome::labelled(&id, &replay, &shared.tables, end, labels.mirror_fs);
                if let Some(map) = &net {
                    labels.try_remap(map);
                }
                container::write(&out.join(format!("{id}.lbl.zst")), &id, labels, None, format).map_err(|e| e.to_string())?;
                Ok::<_, String>((labels.rows(), labels.refusal.is_some(), line))
            })
        },
        |result| match result {
            Ok((n, r, line)) => {
                replays += 1;
                rows += n;
                refused += usize::from(r);
                // One write per line: an O_APPEND write of a whole line, so a kill never leaves half a line.
                if let Err(e) = sink.write_all(format!("{line}\n").as_bytes()) {
                    unwritten.get_or_insert(e.to_string());
                }
            }
            Err(_) => failed += 1,
        },
    );
    if let Some(e) = unwritten {
        return Err(format!("{OUTCOMES}: {e}"));
    }
    let seconds = start.elapsed().as_secs_f64();
    Ok(json!({"replays": replays, "refused": refused, "failed": failed, "rows": rows, "jobs": jobs,
              "seconds": (seconds * 10.0).round() / 10.0, "replays_per_s": replays as f64 / seconds,
              "replays_per_s_per_thread": replays as f64 / seconds / jobs as f64, "rows_per_s": rows as f64 / seconds}))
}

/// Case id → "diagnostic_match in <set>/<file>" for each case a --native expectations file pins as matching its
/// native recording.
fn native_verified(a: &Args) -> Result<BTreeMap<String, String>, String> {
    let mut out = BTreeMap::new();
    for file in a.options.get("native").map(|v| v.split(',').collect::<Vec<_>>()).unwrap_or_default() {
        let path = PathBuf::from(file);
        let name = path.iter().rev().take(2).collect::<Vec<_>>().into_iter().rev().collect::<PathBuf>();
        for (key, case) in read_replay(&path)?["cases"].as_object().ok_or("a --native file holds no cases")? {
            if case["outcome"] == "diagnostic_match" {
                let id = key.rsplit('/').next().unwrap_or(key).to_owned();
                out.insert(id, format!("diagnostic_match in {}", name.display()));
            }
        }
    }
    Ok(out)
}

fn reference(a: &Args) -> Result<bool, String> {
    let pinned: Value = read_replay(&PathBuf::from(a.options.get("pins").ok_or(USAGE)?))?;
    let decision_ticks = pinned["decision_ticks"].as_i64().unwrap_or(5) as i32;
    let shared = shared(a, decision_ticks)?;
    let cases = pinned["cases"].as_object().ok_or("the pins hold no cases")?;
    let found: Vec<PathBuf> = a
        .inputs
        .iter()
        .flat_map(|set| std::fs::read_dir(set.join("battles")).into_iter().flatten().filter_map(|e| e.ok()))
        .map(|e| e.path().join("scenario.json"))
        .filter(|p| cases.contains_key(&replay_id(p)))
        .collect();
    let keep = a.options.get("out").map(PathBuf::from);
    let native = native_verified(a)?;
    let write_beyond = a.options.get("write-beyond").map(PathBuf::from);
    let mut beyond_pin = match (&write_beyond, a.options.get("beyond")) {
        (None, Some(p)) => read_replay(&PathBuf::from(p))?["cases"]
            .as_object()
            .cloned()
            .ok_or("the beyond pin holds no cases")?,
        _ => serde_json::Map::new(),
    };
    let (mut same, mut beyond, mut changed) = (0, BTreeMap::<String, usize>::new(), Vec::new());
    pool(
        &found,
        number(a, "jobs", 4)? as usize,
        |path| {
            let id = replay_id(path);
            let labels = read_replay(path).map(|r| label(&shared, &r));
            (id, labels)
        },
        |(id, labels)| {
            let labels = match labels {
                Ok(labels) => labels,
                Err(e) => return changed.push((id, vec![format!("unreadable: {e}")])),
            };
            let native = native.get(&id).map(String::as_str);
            if write_beyond.is_some()
                && pins::beyond_candidate(&cases[&id], &labels).is_some()
                && !pins::differences(&cases[&id], &labels).is_empty()
            {
                beyond_pin.insert(id.clone(), pins::beyond_entry(&cases[&id], native));
            }
            match pins::verdict(&cases[&id], beyond_pin.get(&id), native, &labels) {
                Verdict::Same => same += 1,
                Verdict::Beyond(reason) => *beyond.entry(reason).or_default() += 1,
                Verdict::Changed(diffs) => {
                    if let Some(dir) = &keep {
                        let _ = std::fs::create_dir_all(dir);
                        let _ = container::write(&dir.join(format!("{id}.lbl.zst")), &id, &labels, None, Format::Dense);
                    }
                    changed.push((id, diffs));
                }
            }
        },
    );
    changed.sort();
    if let Some(p) = &write_beyond {
        let rule = "crsim-label src/pins.rs: reference refused, crsim equal on the reference's rows; mid-battle needs native";
        let out = json!({"rule": rule, "cases": Value::Object(beyond_pin)});
        std::fs::write(p, serde_json::to_string_pretty(&out).map_err(|e| e.to_string())? + "\n").map_err(|e| e.to_string())?;
    }
    let beyond_total: usize = beyond.values().sum();
    let missing = cases.len() - same - beyond_total - changed.len();
    for (reason, n) in &beyond {
        println!("beyond the reference labeller {n}: {reason}");
    }
    for (id, diffs) in changed.iter().take(20) {
        println!("changed {id}: {}", diffs.iter().take(4).cloned().collect::<Vec<_>>().join("; "));
    }
    println!(
        "ref-label: {same} same, {beyond_total} beyond the reference labeller, {} changed, {missing} missing (of {} pinned)",
        changed.len(),
        cases.len()
    );
    Ok(changed.is_empty() && missing == 0)
}

fn main() -> ExitCode {
    fault::quiet_panics();
    let result = args().and_then(|a| match a.command.as_str() {
        "label" => label_files(&a).map(|summary| {
            println!("{summary}");
            true
        }),
        "ref" => reference(&a),
        _ => Err(USAGE.into()),
    });
    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("crsim-label: {e}");
            ExitCode::from(2)
        }
    }
}
