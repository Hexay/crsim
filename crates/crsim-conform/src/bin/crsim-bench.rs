//! crsim-bench steps [--groups refs,gen] [--limit N] [--threads N] [--seconds S] [--tables DIR] [--corpus DIR]
//! crsim-bench mem [--groups refs,gen]: allocs and bytes per step, peak heap, end state size
//! crsim-bench fork [--ticks 500,3000] [--clones 2000] [--cases 6]
//! crsim-bench build [--groups refs,gen] [--reps 5]: battle construction and re-deal cost per case
//! crsim-bench sites [--groups refs,gen] [--every 97] [--depth 2]: allocation sites of the `mem` run, sampled
//! `steps` on 1 thread runs every case once and prints steps/s per group; on N threads each thread
//! cycles the cases for S seconds (default 20) and the rates add up. `fork` times battle.clone().

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use crsim_conform::bench::{self, build, fork, forkmap, mem};
use crsim_tables::Refusal;
use crsim_tables::alloc_count::Counting;
use crsim_tables::alloc_sites;
use crsim_tables::battle::data::game_tables::GameTables;

#[global_allocator]
static ALLOC: Counting<mimalloc::MiMalloc> = Counting(mimalloc::MiMalloc);

fn main() -> ExitCode {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if info.payload().downcast_ref::<Refusal>().is_none() {
            default_hook(info);
        }
    }));
    match main_result() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("crsim-bench: {e}");
            ExitCode::from(2)
        }
    }
}

fn main_result() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let mode = args.next().ok_or("usage: crsim-bench steps|fork [--flag value]..")?;
    let mut options = BTreeMap::new();
    while let Some(flag) = args.next() {
        let key = flag.strip_prefix("--").ok_or_else(|| format!("unexpected argument {flag}"))?;
        options.insert(key.to_owned(), args.next().ok_or_else(|| format!("{flag} needs a value"))?);
    }
    let get = |k: &str, default: &str| options.get(k).cloned().unwrap_or_else(|| default.to_owned());
    let number = |k: &str, default: &str| get(k, default).parse::<u64>().map_err(|e| format!("--{k}: {e}"));
    let home = PathBuf::from(std::env::var_os("HOME").ok_or("HOME unset")?);
    let tables_dir = options.get("tables").map_or_else(|| home.join(".crsim/tables/16.635.8"), PathBuf::from);
    let corpus = match (options.get("corpus"), std::env::var_os("CRSIM_DATA")) {
        (Some(dir), _) => PathBuf::from(dir),
        (None, Some(data)) => PathBuf::from(data).join("crsim-corpus/16.635.8"),
        (None, None) => return Err("no corpus: pass --corpus DIR or set CRSIM_DATA (its crsim-corpus/16.635.8)".into()),
    };
    let tables = Arc::new(GameTables::load(&tables_dir).map_err(|e| format!("{e:?}"))?);
    match mode.as_str() {
        "steps" => {
            let groups = get("groups", "refs,gen");
            let mut cases = bench::cases(&corpus, &groups.split(',').collect::<Vec<_>>())?;
            cases.truncate(number("limit", "100000")? as usize);
            let threads = number("threads", "1")? as usize;
            if threads <= 1 {
                let mut all = bench::Timed::default();
                for (group, timed) in bench::single(&cases, &tables)? {
                    println!("{group}: {} steps, {:.0} steps/s", timed.steps, timed.rate());
                    all.add(timed);
                }
                println!("all: {} steps, {:.0} steps/s", all.steps, all.rate());
            } else {
                let window = Duration::from_secs(number("seconds", "20")?);
                let per = bench::parallel(&cases, &tables, threads, window)?;
                let rates: Vec<String> = per.iter().map(|t| format!("{:.0}", t.rate())).collect();
                let sum: f64 = per.iter().map(bench::Timed::rate).sum();
                println!("threads {threads}: {sum:.0} steps/s (per thread {})", rates.join(" "));
            }
        }
        "mem" => {
            let groups = get("groups", "refs,gen");
            let cases = bench::cases(&corpus, &groups.split(',').collect::<Vec<_>>())?;
            for (group, m) in mem::measure(&cases, &tables)? {
                let per = |x: u64| x as f64 / m.steps.max(1) as f64;
                println!("{group}: {} steps, {:.0} allocs/step, {:.0} B/step, peak heap {} KB, state {} KB",
                         m.steps, per(m.calls), per(m.bytes), m.peak / 1024, m.state / 1024);
            }
        }
        "sites" => {
            let groups = get("groups", "refs,gen");
            let cases = bench::cases(&corpus, &groups.split(',').collect::<Vec<_>>())?;
            alloc_sites::sample_every(number("every", "97")?);
            mem::measure(&cases, &tables)?;
            for (n, bytes, site) in alloc_sites::report(number("depth", "2")? as usize).iter().take(40) {
                println!("{n:>7} {:>7} B/alloc  {site}", bytes / n);
            }
        }
        "build" => {
            let groups = get("groups", "refs,gen");
            let cases = bench::cases(&corpus, &groups.split(',').collect::<Vec<_>>())?;
            let (built, redeal) = build::measure(&cases, &tables, number("reps", "5")? as u32)?;
            for (what, c) in [("build", built), ("re-deal", redeal)] {
                println!("{what}: {:.1} us, {} B, {} allocs (mean of {} cases)", c.micros, c.bytes, c.allocs,
                         cases.len());
            }
        }
        "fork" => {
            let cases = bench::cases(&corpus, &["refs"])?;
            let ticks: Vec<i32> = get("ticks", "500,3000").split(',').map(|t| t.parse().map_err(|e| format!("{e}"))).collect::<Result<_, _>>()?;
            let take = number("cases", "6")? as usize;
            let deepest = ticks.iter().copied().max().unwrap_or(0);
            let chosen: Vec<_> = cases.into_iter().filter(|c| c.ticks > deepest).take(take).collect();
            let clones = number("clones", "2000")? as u32;
            for tick in ticks {
                for f in fork::measure(&chosen, &tables, tick, clones)? {
                    println!("tick {:>5} {:<24} slots {:>4} clone {:>7.2} us {:>8} B {:>6} allocs | live {:>3}: \
                              {:>6.2} us {:>5} allocs, dead: {:>6.2} us {:>5} allocs | clone+step {:>7.2} us",
                             f.tick, f.id, f.slots, f.micros, f.bytes, f.allocs, f.live, f.live_cost.0,
                             f.live_cost.1, f.dead_cost.0, f.dead_cost.1, f.clone_step);
                }
            }
        }
        "forkmap" => {
            let cases = bench::cases(&corpus, &["refs"])?;
            let ticks: Vec<i32> = get("ticks", "600,2400,3600,5000").split(',').map(|t| t.parse().map_err(|e| format!("{e}"))).collect::<Result<_, _>>()?;
            let deepest = ticks.iter().copied().max().unwrap_or(0);
            let chosen: Vec<_> = cases.into_iter().filter(|c| c.ticks > deepest).take(number("cases", "6")? as usize).collect();
            let top = number("top", "30")? as usize;
            for tick in ticks {
                forkmap::print(tick, &forkmap::measure(&chosen, &tables, tick, number("reps", "200")? as u32)?, top);
            }
        }
        other => return Err(format!("unknown mode {other}")),
    }
    Ok(())
}
