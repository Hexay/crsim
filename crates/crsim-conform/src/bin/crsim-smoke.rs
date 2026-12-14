//! crsim-smoke --scenario F --tables DIR --ticks N --out F[.zst] [--shape replay|generated]
//! [--streams rng,events,state,hidden] [--idle true] [--trace FROM..TO [--trace-out F]]
//! Writes the smoke trace format (`smoke_run`) and prints its summary. Exit 0 completed, 1 refused, 2 error.
//! `--trace` also writes the libg-keyed trace of those ticks (default F = OUT.trace.jsonl).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use crsim_conform::sink::{Sink, sorted_line};
use crsim_conform::smoke_run::{Options, run};
use crsim_core::battle::replay::scenario_shape::ScenarioShape;
use crsim_core::battle::unit::world_events::trace_window::TraceWindow;
use crsim_tables::Refusal;
use crsim_tables::battle::data::game_tables::GameTables;

const USAGE: &str = "usage: crsim-smoke --scenario F --tables DIR --ticks N --out F[.zst] \
                     [--shape replay|generated] [--streams rng,events,state,hidden] [--idle true] \
                     [--trace FROM..TO [--trace-out F]]";

#[global_allocator]
static ALLOC: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> ExitCode {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if info.payload().downcast_ref::<Refusal>().is_none() {
            default_hook(info);
        }
    }));
    match main_result() {
        Ok(summary) => {
            println!("{summary}");
            ExitCode::SUCCESS
        }
        Err(e) if e.starts_with("refused: ") => {
            println!("{}", sorted_line(serde_json::json!({ "status": e })));
            ExitCode::from(1)
        }
        Err(e) => {
            eprintln!("crsim-smoke: {e}");
            ExitCode::from(2)
        }
    }
}

fn main_result() -> Result<String, String> {
    let mut options = BTreeMap::new();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => return Ok(USAGE.into()),
            flag if flag.starts_with("--") => {
                let value = args.next().ok_or_else(|| format!("{flag} needs a value"))?;
                options.insert(flag[2..].to_owned(), value);
            }
            other => return Err(format!("unexpected argument {other}; {USAGE}")),
        }
    }
    let required = |k: &str| options.get(k).cloned().ok_or_else(|| format!("--{k} is required; {USAGE}"));
    let tables = GameTables::load(&PathBuf::from(required("tables")?)).map_err(|e| format!("{e:?}"))?;
    let tables = Arc::new(tables);
    let raw = std::fs::read(required("scenario")?).map_err(|e| e.to_string())?;
    let scenario: serde_json::Value = serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
    let shape = ScenarioShape::of(options.get("shape").map_or("replay", String::as_str))
        .map_err(|e| e.message().to_owned())?;
    let ticks = required("ticks")?.parse::<i32>().map_err(|e| e.to_string())?;
    let streams = options.get("streams").map_or("rng,events,state",String::as_str);
    let idle = options.get("idle").is_some_and(|v| v == "true");
    let out = required("out")?;
    let trace = match options.get("trace") {
        Some(spec) => {
            let (from, to) = TraceWindow::parse(spec)?;
            let path = options.get("trace-out").cloned().unwrap_or_else(|| format!("{out}.trace.jsonl"));
            Some((from, to, PathBuf::from(path)))
        }
        None => None,
    };
    let options_run = Options { ticks, streams: streams.split(',').map(str::to_owned).collect(), idle, trace };
    let mut sink = Sink::create(&PathBuf::from(required("out")?)).map_err(|e| e.to_string())?;
    let summary = run(&scenario, &tables, shape, &options_run, &mut sink);
    sink.finish().map_err(|e| e.to_string())?;
    summary.map(sorted_line)
}
