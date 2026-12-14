//! crsim-envref: replays the reference env's recorded decision streams (one JSONL a scenario) on
//! crsim's VecEnv and compares every op's observations, masks, rewards, infos and dones;
//! `--dump SCENARIO OP OUT` writes the full arrays after an op (the reference dump's shape).

mod ops;

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use crsim_tables::battle::data::game_tables::GameTables;

#[global_allocator]
static ALLOC: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("crsim-envref: {e}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<bool, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let get = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned();
    let tables = get("--tables").ok_or("--tables DIR")?;
    let tables = Arc::new(GameTables::load(&PathBuf::from(tables)).map_err(|e| format!("tables: {e:?}"))?);
    let threads: Vec<usize> = get("--threads")
        .unwrap_or_else(|| "1,4".to_owned())
        .split(',')
        .map(|t| t.parse().map_err(|_| format!("--threads {t}")))
        .collect::<Result<_, _>>()?;
    let root = PathBuf::from(get("--root").unwrap_or_else(|| ".".to_owned()));
    if let Some(i) = args.iter().position(|a| a == "--dump") {
        let (file, op, out) = match (args.get(i + 1), args.get(i + 2), args.get(i + 3)) {
            (Some(f), Some(o), Some(x)) => (f, o.parse().map_err(|_| "--dump SCENARIO OP OUT")?, x),
            _ => return Err("--dump SCENARIO OP OUT".to_owned()),
        };
        ops::dump(&tables, &root, &PathBuf::from(file), op, &PathBuf::from(out))?;
        return Ok(true);
    }
    let refs = PathBuf::from(get("--refs").ok_or("--refs DIR (the scenario JSONL files)")?);
    let mut files: Vec<PathBuf> = std::fs::read_dir(&refs)
        .map_err(|e| format!("{}: {e}", refs.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "jsonl"))
        .collect();
    files.sort();
    if files.is_empty() {
        return Err(format!("no scenario files in {}", refs.display()));
    }
    let mut same = 0;
    let mut changed = 0;
    for file in &files {
        for &t in &threads {
            let report = ops::check(&tables, &root, file, t)?;
            let name = file.file_stem().map_or_else(String::new, |s| s.to_string_lossy().into_owned());
            match &report.first_diff {
                None => {
                    same += 1;
                    println!("same     {name} threads {t}: {} ops", report.ops);
                }
                Some(diff) => {
                    changed += 1;
                    println!("changed  {name} threads {t}: {diff}");
                }
            }
        }
    }
    println!("env refs: {same} same, {changed} changed");
    Ok(changed == 0)
}
