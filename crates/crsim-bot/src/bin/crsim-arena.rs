//! crsim-arena --tables DIR --a POLICY --b POLICY [--games N] [--threads T] [--seed S] [--level L]
//!             [--deck-a DECK] [--deck-b DECK|pool] [--info revealed|perfect]
//!             [--model plays.jsonl [--weight all|TARGET/BAND]]
//! --info: what heuristic/planner policies know of the opponent's cards (default revealed, as live).
//! Policies: idle, random, heuristic (all knobs), h0 (none), h:KNOB,KNOB (those on), planner, p:KEY=VAL,..,
//! tables (the replay-learned opponent model; needs --model, as does p:opp_tables=1),
//! noisy:JITTER:DELAY:POLICY (POLICY with human-like placement error in milli-tiles and reaction delay in ticks).
//! DECK: a decks::POOL name or a comma list of card names.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use crsim_bot::arena::{self, Config, GameResult};
use crsim_bot::baseline::{Idle, RandomLegal};
use crsim_bot::belief::Info;
use crsim_bot::decks;
use crsim_bot::heuristic::{Heuristic, Knobs};
use crsim_bot::noisy::Noisy;
use crsim_bot::oppmodel::policy::TablePolicy;
use crsim_bot::oppmodel::tables::{CountTables, Weighting};
use crsim_bot::planner::{PlanConfig, Planner};
use crsim_bot::policy::{Factory, Policy};
use crsim_tables::battle::data::game_tables::GameTables;

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    if let Err(e) = run() {
        eprintln!("crsim-arena: {e}");
        std::process::exit(2);
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let get = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let num = |k: &str, d: u64| get(k).map_or(Ok(d), |v| v.parse::<u64>().map_err(|e| format!("{k}: {e}")));
    let tables_dir = get("--tables").ok_or("--tables DIR is required")?;
    let tables = Arc::new(GameTables::load(&PathBuf::from(tables_dir)).map_err(|e| format!("{e:?}"))?);
    let a_deck = decks::parse(&get("--deck-a").unwrap_or_else(|| "starter".into())).remove(0).1;
    let cfg = Config {
        a_deck,
        b_decks: decks::parse(&get("--deck-b").unwrap_or_else(|| "starter".into())),
        level: num("--level", 11)? as i32,
        games: num("--games", 100)? as usize,
        seed: num("--seed", 1)?,
        threads: num("--threads", 4)? as usize,
    };
    let info = Info::parse(&get("--info").unwrap_or_else(|| "revealed".into()))?;
    let weighting = Weighting::parse(&get("--weight").unwrap_or_else(|| "all".into()))?;
    let model = get("--model").map(|p| CountTables::load(&p, &weighting).map(Arc::new)).transpose()?;
    let a = factory(&get("--a").unwrap_or_else(|| "heuristic".into()), info, model.as_ref())?;
    let b = factory(&get("--b").unwrap_or_else(|| "h0".into()), info, model.as_ref())?;
    let (results, secs) = arena::run(&tables, &cfg, &*a, &*b);
    report(&results, secs);
    if cfg.b_decks.len() > 1 {
        per_deck(&results, &cfg);
    }
    Ok(())
}

fn factory(name: &str, info: Info, model: Option<&Arc<CountTables>>) -> Result<Box<Factory>, String> {
    let heuristic = |knobs: Knobs| -> Box<Factory> { Box::new(move |_| Box::new(Heuristic::new(knobs, info))) };
    let need_model = || model.cloned().ok_or_else(|| format!("{name} needs --model plays.jsonl"));
    // The planner proposes with the same knobs its rollouts run.
    let planner = |cfg: PlanConfig| -> Result<Box<Factory>, String> {
        let model = if cfg.opp_tables { Some(need_model()?) } else { None };
        Ok(Box::new(move |seed| {
            let p = Planner::new(cfg.rollout, cfg, info, seed);
            Box::new(match &model {
                Some(m) => p.with_model(m.clone()),
                None => p,
            }) as Box<dyn Policy>
        }))
    };
    Ok(match name {
        "tables" => {
            let m = need_model()?;
            Box::new(move |seed| Box::new(TablePolicy::new(m.clone(), seed)) as Box<dyn Policy>)
        }
        "idle" => Box::new(|_| Box::new(Idle) as Box<dyn Policy>),
        "random" => Box::new(|seed| Box::new(RandomLegal::new(seed)) as Box<dyn Policy>),
        "heuristic" => heuristic(Knobs::all()),
        "h0" => heuristic(Knobs::none()),
        "planner" => planner(PlanConfig::default())?,
        p if p.starts_with("p:") => planner(PlanConfig::parse(&p[2..])?)?,
        n if n.starts_with("noisy:") => {
            let parts: Vec<&str> = n.splitn(4, ':').collect();
            let [_, jitter, delay, inner] = parts[..] else { return Err(format!("{n}: want noisy:JITTER:DELAY:POLICY")) };
            let jitter: i32 = jitter.parse().map_err(|e| format!("{n} jitter: {e}"))?;
            let delay: u32 = delay.parse().map_err(|e| format!("{n} delay: {e}"))?;
            let inner = factory(inner, info, model)?;
            Box::new(move |seed| Box::new(Noisy::new(inner(seed), jitter, delay, seed)) as Box<dyn Policy>)
        }
        other => heuristic(Knobs::parse(other.strip_prefix("h:").ok_or_else(|| format!("unknown policy {other}"))?)?),
    })
}

/// A's score as a percentage, a draw counting half.
fn winrate(rs: &[&GameResult]) -> f64 {
    let points: f64 = rs.iter().map(|r| (r.score + 1) as f64 / 2.0).sum();
    100.0 * points / rs.len().max(1) as f64
}

fn report(results: &[GameResult], secs: f64) {
    let done: Vec<&GameResult> = results.iter().filter(|r| r.failure.is_none()).collect();
    let n = done.len().max(1) as f64;
    let count = |s: i32| done.iter().filter(|r| r.score == s).count();
    let mean = |f: &dyn Fn(&GameResult) -> f64| done.iter().map(|r| f(r)).sum::<f64>() / n;
    let ticks: i64 = done.iter().map(|r| r.ticks as i64).sum();
    println!(
        "games {} ok {} failed {} | A win {} draw {} loss {} | A winrate {:.1}%",
        results.len(),
        done.len(),
        results.len() - done.len(),
        count(1),
        count(0),
        count(-1),
        winrate(&done)
    );
    println!(
        "crowns A {:.2} B {:.2} | plays A {:.1} B {:.1} | refused A {:.1} B {:.1} | wasted elixir A {:.1} B {:.1}",
        mean(&|r| r.crowns[0] as f64),
        mean(&|r| r.crowns[1] as f64),
        mean(&|r| r.plays[0] as f64),
        mean(&|r| r.plays[1] as f64),
        mean(&|r| r.refused[0] as f64),
        mean(&|r| r.refused[1] as f64),
        mean(&|r| r.wasted[0] as f64 / 10000.0),
        mean(&|r| r.wasted[1] as f64 / 10000.0),
    );
    println!("{:.1}s, {:.0} ticks/s, mean game {:.0} ticks", secs, ticks as f64 / secs, ticks as f64 / n);
    let mut refusals: BTreeMap<&str, u32> = BTreeMap::new();
    for (reason, count) in done.iter().flat_map(|r| r.refusals.iter()) {
        *refusals.entry(reason).or_default() += count;
    }
    if !refusals.is_empty() {
        let per_game: Vec<String> = refusals.iter().map(|(k, v)| format!("{k} {:.1}", *v as f64 / n)).collect();
        println!("A refusals/game: {}", per_game.join(", "));
    }
    for r in results.iter().filter(|r| r.failure.is_some()).take(3) {
        println!("failure: {}", r.failure.as_deref().unwrap_or_default().lines().next().unwrap_or_default());
    }
}

fn per_deck(results: &[GameResult], cfg: &Config) {
    let line: Vec<String> = cfg
        .b_decks
        .iter()
        .enumerate()
        .map(|(i, (name, _))| {
            let rs: Vec<&GameResult> = results.iter().filter(|r| r.b_deck == i && r.failure.is_none()).collect();
            let failed = results.iter().filter(|r| r.b_deck == i && r.failure.is_some()).count();
            let fail = if failed > 0 { format!(" ({failed} failed)") } else { String::new() };
            format!("{name} {:.0}%{fail}", winrate(&rs))
        })
        .collect();
    println!("vs deck: {}", line.join(" | "));
}
