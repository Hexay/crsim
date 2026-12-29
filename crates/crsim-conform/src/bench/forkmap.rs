//! Where a fork's allocations go: every allocation of `battle.clone()` is backtraced and charged to its
//! innermost crsim frame (for derived Clone, the field's line) and, inclusively, to every crsim type whose
//! Clone is on the stack. Also the clone cost per slot kind, live and dead, and clone/drop time.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Instant;

use crsim_core::battle::unit::standard1v1_battle::Standard1v1Battle;
use crsim_tables::alloc_count::measuring;
use crsim_tables::alloc_sites;
use crsim_tables::battle::data::game_tables::GameTables;

use super::{Case, battle};

#[derive(Default, Clone, Copy)]
pub struct Cost {
    pub bytes: u64,
    pub allocs: u64,
}

impl Cost {
    fn add(&mut self, bytes: u64, allocs: u64) {
        self.bytes += bytes;
        self.allocs += allocs;
    }
}

#[derive(Default)]
pub struct Map {
    pub cases: u64,
    pub total: Cost,
    pub clone_us: f64,
    pub drop_us: f64,
    pub slots: u64,
    /// By innermost crsim frame: `fn file:line | source text`.
    pub sites: BTreeMap<String, Cost>,
    /// By every crsim frame on the stack (inclusive): for derived Clone, the field lines down the path.
    pub fields: BTreeMap<String, Cost>,
    /// By slot kind and live/dead: (count, cost).
    pub kinds: BTreeMap<String, (u64, Cost)>,
    source: Source,
}

/// The replay cases stepped to `tick` (those that end first are skipped), each battle's fork charged.
pub fn measure(cases: &[Case], tables: &Arc<GameTables>, tick: i32, reps: u32) -> Result<Map, String> {
    let mut map = Map::default();
    for case in cases {
        let mut b = battle(case, tables)?;
        let mut stepped = 0;
        while stepped < tick && !b.is_over() {
            b.step();
            stepped += 1;
        }
        if stepped == tick {
            map.add_root(&b, &b, reps);
        }
    }
    Ok(map)
}

impl Map {
    /// Charges one fork of `root` (whose battle is `b`): totals, sampled sites, slot kinds, clone/drop time.
    pub fn add_root<T: Clone>(&mut self, root: &T, b: &Standard1v1Battle, reps: u32) {
        self.add_fork(|| root.clone(), b, reps);
    }

    /// As `add_root`, for a fork made by `fork` (e.g. a clone then a determinization).
    pub fn add_fork<R>(&mut self, root: impl Fn() -> R, b: &Standard1v1Battle, reps: u32) {
        self.cases += 1;
        self.slots += b.world.slots.len() as u64;
        let (copy, usage) = measuring(&root);
        drop(copy);
        self.total.add(usage.bytes, usage.calls);
        alloc_sites::sample_every(1);
        let (copy, _) = measuring(&root);
        let samples = alloc_sites::take_samples();
        drop(copy);
        let dump: usize = std::env::var("FORKMAP_DUMP").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
        for (i, (size, trace)) in samples.into_iter().enumerate() {
            let text = trace.to_string();
            if i < dump {
                println!("--- sample {i} ({size} B)\n{text}");
            }
            let frames = frames(&text);
            let size = size as u64;
            let site = frames.first().map_or_else(|| "(no crsim frame)".to_owned(), |(n, at)| self.source.site(n, at));
            self.sites.entry(site).or_default().add(size, 1);
            let path: BTreeSet<String> = frames.iter().map(|(n, at)| self.source.site(n, at)).collect();
            for f in path {
                self.fields.entry(f).or_default().add(size, 1);
            }
        }
        let live: BTreeSet<usize> = b.world.holder.entities().iter().map(|e| e.index()).collect();
        for (i, slot) in b.world.slots.iter().enumerate() {
            let (_, u) = measuring(|| slot.clone());
            let key = format!("{} {}", slot.class_name(), if live.contains(&i) { "live" } else { "dead" });
            let e = self.kinds.entry(key).or_default();
            e.0 += 1;
            e.1.add(u.bytes, u.calls);
        }
        // Batches of 8: a search holds a few forks at once, not hundreds (that would time cache misses).
        let (mut made, mut dropped) = (0.0, 0.0);
        for _ in 0..reps.div_ceil(8) {
            let start = Instant::now();
            let copies: Vec<_> = (0..8).map(|_| std::hint::black_box(root())).collect();
            made += start.elapsed().as_secs_f64();
            let start = Instant::now();
            drop(copies);
            dropped += start.elapsed().as_secs_f64();
        }
        let n = f64::from(reps.div_ceil(8) * 8);
        self.clone_us += made * 1e6 / n;
        self.drop_us += dropped * 1e6 / n;
    }
}

/// Per-case means: totals, slot kinds, then sites and inclusive types ranked by bytes and by allocs.
pub fn print(tick: i32, m: &Map, top: usize) {
    let n = m.cases.max(1) as f64;
    let per = |c: &Cost| (c.bytes as f64 / n / 1024.0, c.allocs as f64 / n);
    let (kb, allocs) = per(&m.total);
    println!("== tick {tick}: {} cases, {:.0} slots, {kb:.1} KB, {allocs:.0} allocs, clone {:.1} us, drop {:.1} us",
             m.cases, m.slots as f64 / n, m.clone_us / n, m.drop_us / n);
    for (k, (count, c)) in &m.kinds {
        let (kb, allocs) = per(c);
        println!("  kind {k:<26} {:>6.1} slots {kb:>8.1} KB {allocs:>7.0} allocs", *count as f64 / n);
    }
    let ranked = |what: &str, map: &BTreeMap<String, Cost>, by_bytes: bool| {
        let mut v: Vec<_> = map.iter().collect();
        v.sort_by_key(|(_, c)| std::cmp::Reverse(if by_bytes { c.bytes } else { c.allocs }));
        println!("  -- {what} by {}", if by_bytes { "bytes" } else { "allocs" });
        for (k, c) in v.into_iter().take(top) {
            let (kb, allocs) = per(c);
            let (pb, pa) = (100.0 * c.bytes as f64 / m.total.bytes.max(1) as f64,
                            100.0 * c.allocs as f64 / m.total.allocs.max(1) as f64);
            println!("  {kb:>8.1} KB {pb:>5.1}% {allocs:>7.0} allocs {pa:>5.1}%  {k}");
        }
    };
    for by_bytes in [true, false] {
        ranked("site", &m.sites, by_bytes);
        ranked("field path (inclusive)", &m.fields, by_bytes);
    }
}

/// The crsim frames of a backtrace, innermost first: (function name, `file:line`).
fn frames(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        let line = line.trim();
        if line.starts_with("at ") {
            continue;
        }
        let name = line.split_once(": ").map_or(line, |(i, n)| if i.parse::<u32>().is_ok() { n } else { line });
        let at = lines.peek().and_then(|l| l.trim().strip_prefix("at ")).unwrap_or("");
        if at.contains("/crates/") && !at.contains("alloc_count.rs") && !at.contains("alloc_sites.rs")
            && !at.contains("/bench/") && !at.contains("/bin/") && !at.contains("/main.rs")
        {
            out.push((name.to_owned(), at.to_owned()));
        }
    }
    out
}

#[derive(Default)]
struct Source {
    files: BTreeMap<String, Vec<String>>,
}

impl Source {
    fn site(&mut self, name: &str, at: &str) -> String {
        let mut parts = at.rsplitn(3, ':');
        let (_col, line, file) = (parts.next(), parts.next(), parts.next().unwrap_or(at));
        let line: usize = line.and_then(|l| l.parse().ok()).unwrap_or(0);
        let text = self.files.entry(file.to_owned()).or_insert_with(|| {
            std::fs::read_to_string(file).map(|s| s.lines().map(str::to_owned).collect()).unwrap_or_default()
        });
        let src = text.get(line.wrapping_sub(1)).map_or("", |s| s.trim());
        let short = file.rsplit("/src/").next().unwrap_or(file);
        let fname = name.split('<').next().unwrap_or(name);
        format!("{fname} {short}:{line} | {src}")
    }
}
