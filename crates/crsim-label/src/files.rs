//! Replay files, their ids, and a thread pool mapping them to output lines in completion order.

use std::collections::HashSet;
use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

/// A replay's id: its file name up to the first dot; a reference case's folder for its `scenario.json`.
pub fn replay_id(path: &Path) -> String {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if name == "scenario.json" {
        return path.parent().and_then(|p| p.file_name()).and_then(|n| n.to_str()).unwrap_or("").to_owned();
    }
    name.split('.').next().unwrap_or("").to_owned()
}

/// Each input file, and each `*.replay.json` of an input folder, sorted per folder.
pub fn replay_files(inputs: &[PathBuf]) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    for input in inputs {
        if !input.is_dir() {
            files.push(input.clone());
            continue;
        }
        let mut found: Vec<PathBuf> = std::fs::read_dir(input)
            .map_err(|e| format!("{}: {e}", input.display()))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.to_str().is_some_and(|s| s.ends_with(".replay.json")))
            .collect();
        found.sort();
        files.extend(found);
    }
    Ok(files)
}

/// The replay document of a file.
pub fn read_replay(path: &Path) -> Result<serde_json::Value, String> {
    let raw = std::fs::read(path).map_err(|e| e.to_string())?;
    serde_json::from_slice(&raw).map_err(|e| e.to_string())
}

/// The ids of an outcome lines file (crsim-outcome's RESULTS, crsim-label's outcomes.jsonl); none if it is missing.
pub fn done_ids(lines: &Path) -> HashSet<String> {
    let Ok(file) = std::fs::File::open(lines) else { return HashSet::new() };
    std::io::BufReader::new(file)
        .lines()
        .map_while(Result::ok)
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(&l).ok())
        .filter_map(|v| v["id"].as_str().map(str::to_owned))
        .collect()
}

/// `work` over `items` on `jobs` threads; `each` sees every result on the calling thread as it completes.
pub fn pool<T: Sync, R: Send>(items: &[T], jobs: usize, work: impl Fn(&T) -> R + Sync, mut each: impl FnMut(R)) {
    let next = AtomicUsize::new(0);
    let (send, receive) = mpsc::channel::<R>();
    std::thread::scope(|scope| {
        for _ in 0..jobs.max(1) {
            let (send, next, work) = (send.clone(), &next, &work);
            scope.spawn(move || {
                while let Some(item) = items.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if send.send(work(item)).is_err() {
                        return;
                    }
                }
            });
        }
        drop(send);
        for result in receive {
            each(result);
        }
    });
}
