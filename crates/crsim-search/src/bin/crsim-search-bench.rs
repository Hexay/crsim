//! crsim-search-bench --tables DIR [--env game|crsim] [--roots R] [--threads T] [--warm TICKS] [--budgets n:m:h,...] [--valued]
//! Decisions/s of the Gumbel search on mid-game roots, per budget (n simulations, m sampled, h rollout decisions).
//! game: crsim-bot's Game warmed heuristic vs heuristic, scripted rollouts. crsim: crsim-env's Env warmed by random
//! plays, wait rollouts. --valued uses a zero-value net stand-in, so leaves are observed and batched as with a real
//! net (its forward cost excluded).

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use crsim_bot::belief::Info;
use crsim_bot::decks;
use crsim_bot::game::Game;
use crsim_bot::heuristic::{Heuristic, Knobs};
use crsim_bot::policy::play_tick;
use crsim_bot::rng::Rng;
use crsim_env::config::EnvConfig;
use crsim_env::env::Env;
use crsim_env::ladder::{ResetArgs, Shared};
use crsim_search::actions::ENV_ACTIONS;
use crsim_search::{Batch, EnvSearch, Evaluator, GameEnv, NoNet, Output, Rollout, SearchConfig, SearchEnv, search};
use crsim_tables::battle::data::game_tables::GameTables;

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

struct ZeroNet;

impl Evaluator for ZeroNet {
    fn evaluate(&mut self, _batch: &Batch, out: &mut Output) {
        out.logits.fill(0.0);
        out.values.fill(0.0);
    }

    fn has_value(&self) -> bool {
        true
    }
}

fn main() {
    if let Err(e) = run() {
        eprintln!("crsim-search-bench: {e}");
        std::process::exit(2);
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let get = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let num = |k: &str, d: usize| get(k).map_or(Ok(d), |v| v.parse::<usize>().map_err(|e| format!("{k}: {e}")));
    let tables = Arc::new(GameTables::load(&PathBuf::from(get("--tables").ok_or("--tables DIR")?)).map_err(|e| format!("{e:?}"))?);
    let (roots, threads, warm) = (num("--roots", 8)?, num("--threads", 4)?, num("--warm", 900)? as i32);
    let budgets = get("--budgets").unwrap_or_else(|| "8:4:8,16:8:8,32:8:8,32:8:16,64:16:8,64:16:16".into());
    let valued = args.iter().any(|a| a == "--valued");
    let kind = get("--env").unwrap_or_else(|| "game".into());
    println!("env {kind} roots {roots} threads {threads} warm {warm} ticks valued {valued}");
    let base = SearchConfig { threads, ..Default::default() };
    match kind.as_str() {
        "game" => {
            let cfg = SearchConfig { heuristic_boost: 2.0, ..base };
            run_budgets(&game_roots(&tables, roots, warm)?, &budgets, cfg, valued)
        }
        "crsim" => {
            let cfg = SearchConfig { rollout: Rollout::Wait, ..base };
            run_budgets(&env_roots(tables, roots, warm)?, &budgets, cfg, valued)
        }
        other => Err(format!("--env game|crsim, not {other}")),
    }
}

fn run_budgets<E: SearchEnv>(envs: &[E], budgets: &str, base: SearchConfig, valued: bool) -> Result<(), String> {
    let seats: Vec<i32> = (0..envs.len() as i32).map(|r| r % 2).collect();
    println!("{:>4} {:>3} {:>3} {:>10} {:>10} {:>8}", "n", "m", "h", "decisions/s", "sims/s", "ms/dec");
    for spec in budgets.split(',') {
        let p: Vec<usize> = spec.split(':').map(|v| v.parse().map_err(|e| format!("{spec}: {e}"))).collect::<Result<_, _>>()?;
        let [n, m, h] = p[..] else { return Err(format!("{spec}: want n:m:h")) };
        let cfg = SearchConfig { simulations: n, sampled: m, horizon: h as i32, ..base };
        let (mut decisions, mut sims, start) = (0usize, 0usize, Instant::now());
        let mut rep = 0u64;
        while start.elapsed().as_secs_f64() < 2.0 {
            let cfg = SearchConfig { seed: rep, ..cfg };
            let out = if valued { search(envs, &seats, &mut ZeroNet, &cfg) } else { search(envs, &seats, &mut NoNet, &cfg) };
            decisions += out.len();
            sims += out.iter().map(|r| r.simulations).sum::<usize>();
            rep += 1;
        }
        let secs = start.elapsed().as_secs_f64();
        println!("{n:>4} {m:>3} {h:>3} {:>10.1} {:>10.0} {:>8.1}", decisions as f64 / secs, sims as f64 / secs, 1000.0 * secs / decisions as f64);
    }
    Ok(())
}

fn deck_pair(r: usize) -> [Vec<String>; 2] {
    let b = decks::POOL[r % decks::POOL.len()].1;
    [decks::STARTER, b].map(|d| d.iter().map(|c| (*c).to_owned()).collect::<Vec<_>>())
}

fn game_roots(tables: &Arc<GameTables>, roots: usize, warm: i32) -> Result<Vec<GameEnv>, String> {
    (0..roots)
        .map(|r| {
            let mut game = Game::ladder(tables, &deck_pair(r), 1000 + r as i32, 11)?;
            let mut p = [0, 1].map(|_| Heuristic::new(Knobs::all(), Info::Revealed));
            while game.tick() < warm && !game.is_over() {
                let [a, b] = &mut p;
                play_tick(&mut game, [a, b], |_, _| {});
            }
            Ok(GameEnv::new(game))
        })
        .collect()
}

fn env_roots(tables: Arc<GameTables>, roots: usize, warm: i32) -> Result<Vec<EnvSearch>, String> {
    let shared = Shared::new(tables, EnvConfig::default())?;
    let mut pool: Vec<String> = Vec::new();
    for c in decks::POOL.iter().flat_map(|(_, d)| d.iter()) {
        if !pool.iter().any(|x| x == c) {
            pool.push((*c).to_owned());
        }
    }
    let pool = Arc::new(pool);
    let mut mask = vec![0u8; ENV_ACTIONS];
    (0..roots)
        .map(|r| {
            let mut env = Env::new(shared.clone());
            env.reset(&ResetArgs { seed: 1000 + r as i32, decks: deck_pair(r), ..Default::default() })?;
            let mut e = EnvSearch::new(env, pool.clone());
            let mut rng = Rng::new(r as u64);
            for _ in 0..warm / shared.config.decision_ticks {
                for seat in 0..2 {
                    e.mask(seat, &mut mask);
                    let open: Vec<i32> = (1..ENV_ACTIONS as i32).filter(|&a| mask[a as usize] == 1).collect();
                    let pick = !open.is_empty() && rng.below(10) < 3;
                    e.apply(seat, if pick { open[rng.below(open.len() as u32) as usize] } else { 0 });
                }
                e.step_decision();
            }
            Ok(e)
        })
        .collect()
}
