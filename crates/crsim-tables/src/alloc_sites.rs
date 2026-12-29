//! Allocation call sites for `crsim-bench sites`: under `alloc_count::measuring`, every `period`-th allocation
//! captures a backtrace; `report` groups them by their first frames in the crsim crates.

use std::backtrace::Backtrace;
use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

static PERIOD: AtomicU64 = AtomicU64::new(0);
static SAMPLES: Mutex<Vec<(usize, Backtrace)>> = Mutex::new(Vec::new());

thread_local! {
    static INSIDE: Cell<bool> = const { Cell::new(false) };
}

/// Samples every `period`-th counted allocation from now on (0: off).
pub fn sample_every(period: u64) {
    PERIOD.store(period, Ordering::Relaxed);
}

pub(crate) fn maybe_sample(call: u64, size: usize) {
    let period = PERIOD.load(Ordering::Relaxed);
    if period == 0 || !call.is_multiple_of(period) || INSIDE.with(Cell::get) {
        return;
    }
    INSIDE.with(|i| i.set(true));
    let trace = Backtrace::force_capture();
    SAMPLES.lock().expect("samples").push((size, trace));
    INSIDE.with(|i| i.set(false));
}

/// The raw samples so far, (size, backtrace), and sampling off.
pub fn take_samples() -> Vec<(usize, Backtrace)> {
    sample_every(0);
    std::mem::take(&mut *SAMPLES.lock().expect("samples"))
}

/// The sampled sites, most frequent first: (samples, bytes, the first `depth` crsim frames as `fn file:line`).
pub fn report(depth: usize) -> Vec<(u64, u64, String)> {
    sample_every(0);
    let samples = std::mem::take(&mut *SAMPLES.lock().expect("samples"));
    let mut by: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    for (size, trace) in samples {
        let text = trace.to_string();
        let mut sites = Vec::new();
        let mut lines = text.lines().peekable();
        while let Some(line) = lines.next() {
            let Some((_, name)) = line.trim().split_once(": ") else { continue };
            let at = lines.peek().and_then(|l| l.trim().strip_prefix("at ")).unwrap_or("");
            // By the file, not the name: inlined frames are named without their crate path.
            let ours = at.contains("/crates/") && !at.contains("alloc_count.rs") && !at.contains("alloc_sites.rs");
            if ours && !name.contains("alloc_count") {
                let file = at.rsplit("/crates/").next().unwrap_or(at);
                let file = file.rsplit_once(':').map_or(file, |(f, _)| f);
                sites.push(format!("{} {file}", short(name)));
                if sites.len() == depth {
                    break;
                }
            }
        }
        let entry = by.entry(sites.join(" <- ")).or_default();
        entry.0 += 1;
        entry.1 += size as u64;
    }
    let mut out: Vec<_> = by.into_iter().map(|(k, (n, b))| (n, b, k)).collect();
    out.sort_by_key(|&(n, _, _)| std::cmp::Reverse(n));
    out
}

/// The function's last path segment, generics and hash dropped.
fn short(name: &str) -> &str {
    let name = name.rsplit_once("::h").filter(|(_, h)| h.len() == 16).map_or(name, |(n, _)| n);
    let name = name.split_once("::<").map_or(name, |(n, _)| n);
    name.rsplit("::").next().unwrap_or(name)
}
