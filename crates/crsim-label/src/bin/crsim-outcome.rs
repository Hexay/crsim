//! crsim-outcome --tables DIR --out RESULTS.jsonl [--jobs 4] REPLAY_OR_DIR...
//! One outcome line per replay (crsim_label::outcome), appended; ids already in RESULTS are skipped, so a
//! rerun over a grown walk only runs the new replays. A DIR contributes its `*.replay.json` files.
//! `--trace FROM..TO [--trace-out F]` with one replay: its line into OUT and the libg-keyed trace of those
//! ticks into F (default OUT.trace.jsonl).

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use crsim_core::battle::unit::world_events::trace_window::TraceWindow;
use crsim_label::files::{done_ids, pool, read_replay, replay_files, replay_id};
use crsim_label::outcome::{outcome, outcome_traced};
use crsim_tables::Refusal;
use crsim_tables::battle::data::game_tables::GameTables;

#[global_allocator]
static ALLOC: mimalloc::MiMalloc = mimalloc::MiMalloc;

const USAGE: &str = "usage: crsim-outcome --tables DIR --out RESULTS.jsonl [--jobs N] \
                     [--trace FROM..TO [--trace-out F]] REPLAY_OR_DIR...";

fn main() -> ExitCode {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if info.payload().downcast_ref::<Refusal>().is_none() {
            default_hook(info);
        }
    }));
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("crsim-outcome: {e}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<(), String> {
    let (mut tables, mut out, mut jobs, mut inputs) = (None, None, 4usize, Vec::new());
    let (mut trace, mut trace_out) = (None, None);
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--tables" => tables = args.next().map(PathBuf::from),
            "--out" => out = args.next().map(PathBuf::from),
            "--trace" => trace = args.next(),
            "--trace-out" => trace_out = args.next().map(PathBuf::from),
            "--jobs" => jobs = args.next().and_then(|j| j.parse().ok()).ok_or(USAGE)?,
            "-h" | "--help" => return Err(USAGE.into()),
            other => inputs.push(PathBuf::from(other)),
        }
    }
    let (tables, out) = (tables.ok_or(USAGE)?, out.ok_or(USAGE)?);
    let tables = Arc::new(GameTables::load(&tables).map_err(|e| format!("{e:?}"))?);
    if let Some(spec) = trace {
        return traced(&tables, &out, &spec, trace_out, &inputs);
    }
    let done = done_ids(&out);
    let todo: Vec<PathBuf> =
        replay_files(&inputs)?.into_iter().filter(|p| !done.contains(&replay_id(p))).collect();
    eprintln!("crsim-outcome: {} to run, {} already in {}", todo.len(), done.len(), out.display());
    let mut sink = std::fs::OpenOptions::new().create(true).append(true).open(&out).map_err(|e| e.to_string())?;
    let mut n = 0;
    pool(
        &todo,
        jobs,
        |path| match read_replay(path) {
            Ok(scenario) => outcome(&replay_id(path), &scenario, &tables),
            Err(e) => serde_json::json!({"id": replay_id(path), "status": "error", "error": e}),
        },
        |line| {
            let _ = writeln!(sink, "{line}");
            n += 1;
            if n % 1000 == 0 {
                let _ = sink.flush();
                eprintln!("{n}/{}", todo.len());
            }
        },
    );
    sink.flush().map_err(|e| e.to_string())
}

/// `--trace FROM..TO`: one replay's outcome line (overwriting OUT) and its libg-keyed trace.
fn traced(tables: &Arc<GameTables>, out: &Path, spec: &str, trace_out: Option<PathBuf>, inputs: &[PathBuf]) -> Result<(), String> {
    let files = replay_files(inputs)?;
    let [path] = files.as_slice() else { return Err(format!("--trace takes one replay, got {}", files.len())) };
    let (from, to) = TraceWindow::parse(spec)?;
    let trace_path = trace_out.unwrap_or_else(|| PathBuf::from(format!("{}.trace.jsonl", out.display())));
    let mut file = BufWriter::new(File::create(&trace_path).map_err(|e| e.to_string())?);
    let scenario = read_replay(path)?;
    let line = outcome_traced(&replay_id(path), &scenario, tables, Some(&mut TraceWindow::new(from, to, &mut file)));
    file.flush().map_err(|e| e.to_string())?;
    std::fs::write(out, format!("{line}\n")).map_err(|e| e.to_string())
}
