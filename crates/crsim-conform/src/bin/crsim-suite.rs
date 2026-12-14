//! crsim-suite --references DIR --tables DIR --expectations DIR [--threads N]
//! The reference suite's runner: runs every case of the references folder, writes
//! DIR/<version>.json in the expectations format and prints the outcome counts. Exit 2 on error.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use crsim_conform::suite;
use crsim_tables::Refusal;
use crsim_tables::battle::data::game_tables::GameTables;

const USAGE: &str = "usage: crsim-suite --references DIR --tables DIR --expectations DIR [--threads N]";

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
        Ok(line) => {
            println!("{line}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("crsim-suite: {e}");
            ExitCode::from(2)
        }
    }
}

fn main_result() -> Result<String, String> {
    let mut options = BTreeMap::new();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let Some(name) = arg.strip_prefix("--") else {
            return Err(format!("unexpected argument {arg}; {USAGE}"));
        };
        let value = args.next().ok_or_else(|| format!("{arg} needs a value"))?;
        options.insert(name.to_owned(), value);
    }
    let required = |k: &str| options.get(k).map(PathBuf::from).ok_or_else(|| format!("--{k} is required; {USAGE}"));
    let threads = options.get("threads").map_or(Ok(4), |t| t.parse::<usize>()).map_err(|e| e.to_string())?;
    let references = suite::load(&required("references")?)?;
    let tables = Arc::new(GameTables::load(&required("tables")?).map_err(|e| format!("{e:?}"))?);
    suite::check_content(&references, &tables)?;
    let results = suite::run_all(&references.cases, &tables, threads);
    let file = required("expectations")?.join(format!("{}.json", references.version));
    suite::write_expectations(&file, &references.version, &results).map_err(|e| e.to_string())?;
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for (_, outcome) in &results {
        let name = outcome.get("outcome").and_then(|v| v.as_str()).unwrap_or("");
        *counts.entry(name.to_owned()).or_default() += 1;
    }
    Ok(format!("wrote {}: {counts:?}", file.display()))
}
