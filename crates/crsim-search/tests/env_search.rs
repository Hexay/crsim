//! The search over crsim-env's Env. Needs the game tables (CRSIM_TABLES, default ~/.crsim/tables/16.635.8); skipped without them.

use std::path::PathBuf;
use std::sync::Arc;

use crsim_bot::decks;
use crsim_bot::rng::Rng;
use crsim_env::config::EnvConfig;
use crsim_env::env::Env;
use crsim_env::ladder::{ResetArgs, Shared};
use crsim_search::actions::{ENV_ACTIONS, JOINT, joint_mask};
use crsim_search::{EnvSearch, NoNet, Rollout, SearchConfig, SearchEnv, SearchResult, search};
use crsim_tables::battle::data::game_tables::GameTables;

fn shared() -> Option<Arc<Shared>> {
    let dir = std::env::var("CRSIM_TABLES")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".crsim/tables/16.635.8"));
    if !dir.is_dir() {
        eprintln!("skipped: no game tables at {}", dir.display());
        return None;
    }
    let tables = Arc::new(GameTables::load(&dir).expect("tables load"));
    Some(Shared::new(tables, EnvConfig::default()).expect("shared"))
}

fn owned(d: &[&str; 8]) -> Vec<String> {
    d.iter().map(|c| (*c).to_owned()).collect()
}

fn pool() -> Arc<Vec<String>> {
    let mut cards: Vec<String> = Vec::new();
    for (_, d) in decks::POOL.iter() {
        for c in d {
            if !cards.iter().any(|x| x == c) {
                cards.push((*c).to_owned());
            }
        }
    }
    Arc::new(cards)
}

/// A battle stepped `decisions` decisions with random open actions (3 in 10 a play), as `EnvSearch`.
fn battle(shared: &Arc<Shared>, seed: i32, decisions: usize) -> EnvSearch {
    let mut env = Env::new(shared.clone());
    let b = decks::POOL[seed as usize % decks::POOL.len()].1;
    let args = ResetArgs { seed, decks: [owned(&decks::STARTER), owned(&b)], ..Default::default() };
    env.reset(&args).expect("reset");
    let mut e = EnvSearch::new(env, pool());
    let mut rng = Rng::new(seed as u64);
    let mut mask = vec![0u8; ENV_ACTIONS];
    for _ in 0..decisions {
        for seat in 0..2 {
            e.mask(seat, &mut mask);
            let open: Vec<i32> = (1..ENV_ACTIONS as i32).filter(|&a| mask[a as usize] == 1).collect();
            let a = if !open.is_empty() && rng.below(10) < 3 { open[rng.below(open.len() as u32) as usize] } else { 0 };
            e.apply(seat, a);
        }
        e.step_decision();
    }
    e
}

fn cfg(threads: usize) -> SearchConfig {
    SearchConfig { sampled: 8, simulations: 16, horizon: 6, threads, seed: 7, rollout: Rollout::Wait, ..Default::default() }
}

fn same(a: &[SearchResult], b: &[SearchResult]) -> bool {
    a.iter().zip(b).all(|(x, y)| x.joint == y.joint && x.policy == y.policy && x.root_value == y.root_value)
}

#[test]
fn env_search_is_deterministic_legal_and_normalised() {
    let Some(shared) = shared() else { return };
    let roots: Vec<EnvSearch> = (0..4).map(|s| battle(&shared, 100 + s, 60 + 20 * s as usize)).collect();
    let seats = [0, 1, 0, 1];
    let one = search(&roots, &seats, &mut NoNet, &cfg(1));
    let three = search(&roots, &seats, &mut NoNet, &cfg(3));
    assert!(same(&one, &three), "1 vs 3 threads differ");
    let mut mask = vec![0u8; ENV_ACTIONS];
    let mut legal = vec![false; JOINT];
    for ((r, root), &seat) in one.iter().zip(&roots).zip(&seats) {
        root.mask(seat, &mut mask);
        joint_mask(&mask, &mut legal);
        assert!(legal[r.joint], "chose a closed action");
        assert_eq!(mask[r.env_action as usize], 1);
        let total: f32 = r.policy.iter().sum();
        assert!((total - 1.0).abs() < 1e-4, "policy sums to {total}");
        assert!(r.policy.iter().zip(&legal).all(|(p, &l)| l || *p == 0.0));
    }
}

#[test]
fn determinize_keeps_the_seats_view_and_deals_unseen_from_the_pool() {
    let Some(shared) = shared() else { return };
    let root = battle(&shared, 211, 120);
    let mut fork = root.clone();
    fork.determinize(0, 99);
    assert_eq!(fork.leak_fallbacks, 0);
    let seen = root.env.ladder().enemy_seen(0).to_vec();
    assert_eq!(fork.env.ladder().enemy_seen(0), &seen[..]);
    let (mut a, mut b) = (vec![0i32; crsim_search::actions::OBS_INTS], vec![0i32; crsim_search::actions::OBS_INTS]);
    root.observe(0, &mut a);
    fork.observe(0, &mut b);
    assert_eq!(a, b, "a seat's fork shows the seat the same observation");
    let (mut x, mut y) = (root.clone(), root.clone());
    x.determinize(0, 5);
    y.determinize(0, 5);
    for _ in 0..20 {
        for e in [&mut x, &mut y] {
            e.apply(0, 0);
            e.apply(1, 0);
            e.step_decision();
        }
    }
    x.observe(1, &mut a);
    y.observe(1, &mut b);
    assert_eq!(a, b, "same seed, same determinization");
}
