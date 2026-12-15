//! crsim-envbench --tables DIR [--decisions N] [--count N] [--threads 1,2,4,8] [--sites EVERY]: decisions/s of one
//! Env and of a VecEnv per thread count (each step writes obs + mask), fork/lookahead cost, allocations per
//! new/reset/decision/fork (with --sites, the sampled allocation sites of the decisions). `--resets N`: resets only.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use crsim_env::config::EnvConfig;
use crsim_env::env::Env;
use crsim_env::ladder::{ResetArgs, Shared};
use crsim_env::random::SplittableRandom;
use crsim_env::schema::len::ACTIONS;
use crsim_env::vector::VecEnv;
use crsim_tables::alloc_count::{Counting, Usage, measuring};
use crsim_tables::alloc_sites;
use crsim_tables::battle::data::game_tables::GameTables;

#[global_allocator]
static ALLOC: Counting<mimalloc::MiMalloc> = Counting(mimalloc::MiMalloc);

const DECKS: [[&str; 8]; 2] = [
    ["Knight", "Archer", "Fireball", "Arrows", "Giant", "Musketeer", "MiniPekka", "Valkyrie"],
    ["Golem", "Skeletons", "BabyDragon", "Cannon", "Fireball", "Log", "Musketeer", "IceGolemite"],
];

fn args(seed: i32) -> ResetArgs {
    let deck = |d: usize| DECKS[d].iter().map(|c| (*c).to_owned()).collect::<Vec<_>>();
    ResetArgs { seed, decks: [deck(0), deck(1)], slots: [vec![0; 8], vec![0; 8]], setups: [None, None] }
}

/// A legal action, a play one time in four.
fn draw(mask: &[u8], random: &mut SplittableRandom) -> i32 {
    if random.next_int_below(4) != 0 {
        return 0;
    }
    let open = mask[1..].iter().filter(|&&m| m != 0).count() as i32;
    if open == 0 {
        return 0;
    }
    let mut k = random.next_int_below(open);
    for (a, &m) in mask.iter().enumerate().skip(1) {
        if m != 0 {
            if k == 0 {
                return a as i32;
            }
            k -= 1;
        }
    }
    0
}

fn single(shared: &Arc<Shared>, decisions: usize) -> f64 {
    let mut env = Env::new(shared.clone());
    let mut random = SplittableRandom::new(1);
    let mut seed = 0;
    env.reset(&args(seed)).expect("a reset");
    let t = Instant::now();
    for _ in 0..decisions {
        if env.done() {
            seed += 1;
            env.reset(&args(seed)).expect("a reset");
        }
        let (a0, a1) = (draw(env.mask_of(0), &mut random), draw(env.mask_of(1), &mut random));
        env.step(a0, a1);
    }
    decisions as f64 / t.elapsed().as_secs_f64()
}

fn vector(shared: &Arc<Shared>, count: usize, threads: usize, steps: usize) -> f64 {
    let mut v = VecEnv::new(shared.clone(), count, threads).expect("a vector");
    let seeds: Vec<i32> = (0..count as i32).collect();
    v.reset(&seeds, seeds.iter().map(|&s| args(s)).collect()).expect("a reset");
    let mut random = SplittableRandom::new(2);
    let t = Instant::now();
    for _ in 0..steps {
        for i in 0..2 * count {
            v.actions[i] = draw(&v.masks[i * ACTIONS..(i + 1) * ACTIONS], &mut random);
        }
        v.step().expect("a step");
    }
    (count * steps) as f64 / t.elapsed().as_secs_f64()
}

/// Microseconds per full fork, per seat fork (withdraw + reseed + shuffle) and per lookahead request.
fn forks(shared: &Arc<Shared>, n: usize) -> (f64, f64, f64) {
    let mut env = Env::new(shared.clone());
    let mut random = SplittableRandom::new(3);
    env.reset(&args(5)).expect("a reset");
    for _ in 0..300 {
        let (a0, a1) = (draw(env.mask_of(0), &mut random), draw(env.mask_of(1), &mut random));
        env.step(a0, a1);
    }
    let t = Instant::now();
    for _ in 0..n {
        std::hint::black_box(env.fork().expect("a fork"));
    }
    let full = t.elapsed().as_secs_f64() * 1e6 / n as f64;
    let t = Instant::now();
    for i in 0..n {
        std::hint::black_box(env.fork_as_seat(0, Some(i as i64), Some(i as i64)).expect("a seat fork"));
    }
    let seat = t.elapsed().as_secs_f64() * 1e6 / n as f64;
    let mut v = VecEnv::new(shared.clone(), 1, 1).expect("a vector");
    v.reset(&[5], vec![args(5)]).expect("a reset");
    for _ in 0..300 {
        for i in 0..2 {
            v.actions[i] = draw(&v.masks[i * ACTIONS..(i + 1) * ACTIONS], &mut random);
        }
        v.step().expect("a step");
    }
    let requests = 64;
    let t = Instant::now();
    let rounds = (n / requests).max(1);
    for _ in 0..rounds {
        let actions: Vec<i32> = (0..requests).map(|_| draw(&v.masks[..ACTIONS], &mut random)).collect();
        std::hint::black_box(v.lookahead(&vec![0; requests], &vec![0; requests], &actions, 5).expect("a lookahead"));
    }
    let look = t.elapsed().as_secs_f64() * 1e6 / (rounds * requests) as f64;
    (full, seat, look)
}

/// Allocation calls and bytes per Env::new, reset, decision and fork (single thread), averaged over `n`.
fn memory(shared: &Arc<Shared>, n: usize, sites: u64) {
    let per = |u: Usage, k: usize| format!("{:.0} allocs {:.0} B", u.calls as f64 / k as f64, u.bytes as f64 / k as f64);
    let (mut env, built) = measuring(|| Env::new(shared.clone()));
    let t = Instant::now();
    let ((), reset) = measuring(|| {
        for seed in 0..n as i32 {
            env.reset(&args(seed)).expect("a reset");
        }
    });
    let reset_us = t.elapsed().as_secs_f64() * 1e6 / n as f64;
    let mut random = SplittableRandom::new(4);
    alloc_sites::sample_every(sites);
    let ((), steps) = measuring(|| {
        let mut seed = 0;
        for _ in 0..n * 20 {
            if env.done() {
                seed += 1;
                env.reset(&args(seed)).expect("a reset");
            }
            let (a0, a1) = (draw(env.mask_of(0), &mut random), draw(env.mask_of(1), &mut random));
            env.step(a0, a1);
        }
    });
    let (copies, fork) = measuring(|| (0..n).map(|_| env.fork().expect("a fork")).collect::<Vec<_>>());
    drop(copies);
    for (count, bytes, site) in alloc_sites::report(2).iter().take(30) {
        println!("site {count:>6} {:>6} B/alloc  {site}", bytes / count);
    }
    println!("mem: new {}, reset {reset_us:.1} us {}, decision {}, fork {} (tick {})", per(built, 1),
             per(reset, n), per(steps, n * 20), per(fork, n), env.ladder().tick());
}

/// `--resets N`: only warm resets (after 50), for `perf stat`: µs per reset over N, then allocation calls
/// and bytes per reset over N more (counted apart, the counting slows them).
fn resets(shared: &Arc<Shared>, n: usize) {
    let mut env = Env::new(shared.clone());
    let mut run = |seeds: std::ops::Range<i32>| seeds.for_each(|seed| env.reset(&args(seed)).expect("a reset"));
    run(0..50);
    let t = Instant::now();
    run(0..n as i32);
    let us = t.elapsed().as_secs_f64() * 1e6 / n as f64;
    let ((), used) = measuring(|| run(0..n as i32));
    println!("reset: {us:.1} us, {:.0} allocs, {:.0} B", used.calls as f64 / n as f64, used.bytes as f64 / n as f64);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let get = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned();
    let tables = PathBuf::from(get("--tables").expect("--tables DIR"));
    if let Some(n) = get("--resets") {
        let tables = Arc::new(GameTables::load(&tables).expect("tables"));
        resets(&Shared::new(tables, EnvConfig::default()).expect("a config"), n.parse().expect("--resets N"));
        return;
    }
    let decisions: usize = get("--decisions").map_or(20_000, |d| d.parse().expect("--decisions N"));
    let count: usize = get("--count").map_or(64, |d| d.parse().expect("--count N"));
    let threads: Vec<usize> = get("--threads")
        .unwrap_or_else(|| "1,2,4,8".to_owned())
        .split(',')
        .map(|t| t.parse().expect("--threads 1,2,.."))
        .collect();
    let tables = Arc::new(GameTables::load(&tables).expect("tables"));
    let shared = Shared::new(tables, EnvConfig::default()).expect("a config");
    memory(&shared, 50, get("--sites").map_or(0, |s| s.parse().expect("--sites N")));
    println!("single env: {:.0} decisions/s (obs + mask both seats)", single(&shared, decisions));
    let base = vector(&shared, count, 1, decisions / count);
    for &t in &threads {
        let rate = if t == 1 { base } else { vector(&shared, count, t, decisions / count) };
        println!("vec env {count} x {t} threads: {rate:.0} env-decisions/s ({:.2}x)", rate / base);
    }
    let (full, seat, look) = forks(&shared, 2000);
    println!("fork: full {full:.1} us, seat (withdraw + reseed + shuffle) {seat:.1} us, lookahead 5 ticks {look:.1} us/request");
}
