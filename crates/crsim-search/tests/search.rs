//! Needs the game tables (CRSIM_TABLES, default ~/.crsim/tables/16.635.8); skipped without them.

use std::path::PathBuf;
use std::sync::Arc;

use crsim_bot::decks;
use crsim_bot::game::Game;
use crsim_search::actions::{self, ENV_ACTIONS, JOINT};
use crsim_search::{GameEnv, NoNet, SearchConfig, SearchEnv, SearchResult, search};
use crsim_tables::battle::data::game_tables::GameTables;

fn tables() -> Option<Arc<GameTables>> {
    let dir = std::env::var("CRSIM_TABLES")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".crsim/tables/16.635.8"));
    if !dir.is_dir() {
        eprintln!("skipped: no game tables at {}", dir.display());
        return None;
    }
    Some(Arc::new(GameTables::load(&dir).expect("tables load")))
}

fn env(tables: &Arc<GameTables>, seed: i32) -> GameEnv {
    let b = decks::POOL[seed as usize % decks::POOL.len()].1;
    let decks = [decks::STARTER, b].map(|d| d.iter().map(|c| (*c).to_owned()).collect::<Vec<_>>());
    GameEnv::new(Game::ladder(tables, &decks, seed, 11).expect("a ladder game"))
}

/// Steps both seats on the scripted policy until `tick`.
fn advance(e: &mut GameEnv, tick: i32) {
    while e.game.tick() < tick && e.terminal(0).is_none() {
        let (a, b) = (e.rollout_action(0), e.rollout_action(1));
        e.apply(0, a);
        e.apply(1, b);
        e.step_decision();
    }
}

fn small(threads: usize, seed: u64) -> SearchConfig {
    SearchConfig { sampled: 4, simulations: 8, horizon: 6, threads, seed, heuristic_boost: 2.0, ..Default::default() }
}

fn assert_valid(r: &SearchResult, mask: &[u8]) {
    let mut legal = vec![false; JOINT];
    actions::joint_mask(mask, &mut legal);
    assert!(legal[r.joint], "chosen joint action {} is illegal", r.joint);
    assert_eq!(mask[r.env_action as usize], 1, "env action {} is masked", r.env_action);
    let sum: f32 = r.policy.iter().sum();
    assert!((sum - 1.0).abs() < 1e-4, "policy sums to {sum}");
    assert!(r.policy.iter().zip(&legal).all(|(&p, &l)| l || p == 0.0), "policy mass on an illegal action");
}

#[test]
fn same_seeds_same_results_on_any_thread_count() {
    let Some(t) = tables() else { return };
    let mut roots: Vec<GameEnv> = (0..3).map(|s| env(&t, s)).collect();
    for r in &mut roots {
        advance(r, 400);
    }
    let seats = [0, 1, 0];
    let one = search(&roots, &seats, &mut NoNet, &small(1, 7));
    let four = search(&roots, &seats, &mut NoNet, &small(4, 7));
    let again = search(&roots, &seats, &mut NoNet, &small(3, 7));
    for ((a, b), c) in one.iter().zip(&four).zip(&again) {
        assert_eq!((a.joint, a.simulations), (b.joint, b.simulations));
        assert_eq!(a.policy, b.policy);
        assert_eq!(a.policy, c.policy);
        let qa: Vec<_> = a.candidates.iter().map(|c| (c.joint, c.q.to_bits(), c.visits)).collect();
        let qb: Vec<_> = b.candidates.iter().map(|c| (c.joint, c.q.to_bits(), c.visits)).collect();
        assert_eq!(qa, qb);
    }
}

#[test]
fn chosen_actions_are_legal_and_given_through_whole_games() {
    let Some(t) = tables() else { return };
    let mut games: Vec<GameEnv> = (0..2).map(|s| env(&t, 40 + s)).collect();
    let mut mask = vec![0u8; ENV_ACTIONS];
    let mut plays = 0;
    for decision in 0..240u64 {
        for g in games.iter_mut() {
            if g.terminal(0).is_some() {
                continue;
            }
            g.mask(0, &mut mask);
            let r = search(std::slice::from_ref(g), &[0], &mut NoNet, &small(2, decision)).remove(0);
            assert_valid(&r, &mask);
            plays += usize::from(r.env_action != 0);
            let theirs = g.rollout_action(1);
            g.apply(0, r.env_action);
            g.apply(1, theirs);
            g.step_decision();
        }
    }
    assert!(plays > 10, "the search played {plays} cards");
    for g in &games {
        assert_eq!(g.refused, [0, 0], "a masked-open play was refused at its giving");
    }
}

#[test]
fn budget_is_spent_by_sequential_halving() {
    let Some(t) = tables() else { return };
    let mut root = env(&t, 5);
    advance(&mut root, 600);
    let mut mask = vec![0u8; ENV_ACTIONS];
    for _ in 0..200 {
        root.mask(0, &mut mask);
        if mask[1..].iter().any(|&b| b != 0) {
            break;
        }
        root.step_decision();
    }
    assert!(mask[1..].iter().any(|&b| b != 0), "no play opened: the root offers only waits");
    for (m, n) in [(4usize, 8usize), (8, 24), (16, 64)] {
        let cfg = SearchConfig { sampled: m, simulations: n, horizon: 2, threads: 4, ..Default::default() };
        let r = search(std::slice::from_ref(&root), &[0], &mut NoNet, &cfg).remove(0);
        let visits: u32 = r.candidates.iter().map(|c| c.visits).sum();
        assert_eq!(visits as usize, r.simulations);
        assert!(r.simulations <= n, "m {m}: {} sims for a budget of {n}", r.simulations);
        assert_eq!(r.candidates.len(), m);
        let best = r.candidates.iter().find(|c| c.joint == r.joint).expect("the chosen one is a candidate");
        assert_eq!(best.visits, r.candidates.iter().map(|c| c.visits).max().unwrap(), "the survivor is the most visited");
    }
}
