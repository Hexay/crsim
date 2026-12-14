//! Same seeds, decks and actions give the same arrays, on any thread count and through a fork.
//! Needs the game tables (CRSIM_TABLES, default ~/.crsim/tables/16.635.8); skipped without them.
//! Byte-exactness against the reference env is `crsim-envref`.

use std::path::PathBuf;
use std::sync::Arc;

use crsim_env::config::EnvConfig;
use crsim_env::env::Env;
use crsim_env::ladder::{ResetArgs, Shared};
use crsim_env::random::SplittableRandom;
use crsim_env::schema::len::ACTIONS;
use crsim_env::vector::VecEnv;
use crsim_tables::battle::data::game_tables::GameTables;

const DECK: [&str; 8] = ["Knight", "Archer", "Fireball", "Arrows", "Giant", "Musketeer", "MiniPekka", "Valkyrie"];

fn shared() -> Option<Arc<Shared>> {
    let dir = std::env::var("CRSIM_TABLES")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".crsim/tables/16.635.8"));
    if !dir.is_dir() {
        eprintln!("skipped: no game tables at {}", dir.display());
        return None;
    }
    let tables = Arc::new(GameTables::load(&dir).expect("tables load"));
    Some(Shared::new(tables, EnvConfig::default()).expect("a config"))
}

fn args(seed: i32) -> ResetArgs {
    let deck: Vec<String> = DECK.iter().map(|c| (*c).to_owned()).collect();
    ResetArgs { seed, decks: [deck.clone(), deck], slots: [vec![0; 8], vec![0; 8]], setups: [None, None] }
}

/// A legal action of the seat's mask, drawn by `random`.
fn draw(mask: &[u8], random: &mut SplittableRandom) -> i32 {
    let open: Vec<i32> = (0..ACTIONS as i32).filter(|&a| mask[a as usize] != 0).collect();
    if open.is_empty() || random.next_int_below(4) != 0 { 0 } else { open[random.next_int_below(open.len() as i32) as usize] }
}

fn play(env: &mut Env, decisions: usize, random: &mut SplittableRandom) -> Vec<i32> {
    let mut trace = Vec::new();
    for _ in 0..decisions {
        if env.done() {
            break;
        }
        let (a0, a1) = (draw(env.mask_of(0), random), draw(env.mask_of(1), random));
        env.step(a0, a1);
        trace.extend_from_slice(env.obs(0));
        trace.extend_from_slice(env.obs(1));
        trace.extend_from_slice(env.info());
    }
    trace
}

#[test]
fn same_seed_and_actions_give_the_same_trace() {
    let Some(shared) = shared() else { return };
    let run = || {
        let mut env = Env::new(shared.clone());
        env.reset(&args(7)).expect("a reset");
        play(&mut env, 300, &mut SplittableRandom::new(3))
    };
    assert_eq!(run(), run());
}

#[test]
fn a_full_fork_plays_on_as_its_source() {
    let Some(shared) = shared() else { return };
    let mut env = Env::new(shared);
    env.reset(&args(11)).expect("a reset");
    play(&mut env, 120, &mut SplittableRandom::new(5));
    let mut fork = env.fork().expect("a fork");
    assert_eq!(fork.buffers(), env.buffers());
    assert_eq!(play(&mut fork, 200, &mut SplittableRandom::new(9)), play(&mut env, 200, &mut SplittableRandom::new(9)));
}

#[test]
fn empty_slot_flags_play_plain_and_a_seat_forks() {
    let Some(shared) = shared() else { return };
    let mut env = Env::new(shared);
    let plain = ResetArgs { slots: [Vec::new(), Vec::new()], ..args(13) };
    env.reset(&plain).expect("empty slot flags play every card plain");
    assert_eq!(env.ladder().slots()[1], vec![0; 8]);
    play(&mut env, 60, &mut SplittableRandom::new(2));
    assert_eq!(env.ladder().enemy_unseen_slots(0).len() + env.ladder().enemy_dealt(0).len(), 8);
    assert!(env.ladder().enemy_seen(0).iter().all(|c| env.ladder().enemy_dealt(0).contains(c)));
    env.fork_as_seat(0, Some(1), Some(2)).expect("a seat fork");
    let short = ResetArgs { slots: [vec![0; 3], vec![0; 8]], ..args(13) };
    assert!(env.reset(&short).is_err(), "three slot flags are refused");
}

#[test]
fn thread_counts_give_the_same_arrays() {
    let Some(shared) = shared() else { return };
    let run = |threads| {
        let mut v = VecEnv::new(shared.clone(), 6, threads).expect("a vector");
        let seeds: Vec<i32> = (0..6).map(|i| 100 + i).collect();
        v.reset(&seeds, (0..6).map(|i| args(100 + i)).collect()).expect("a reset");
        let mut random = SplittableRandom::new(1);
        let mut trace = Vec::new();
        for _ in 0..150 {
            for i in 0..12 {
                let mask = &v.masks[i * ACTIONS..(i + 1) * ACTIONS];
                v.actions[i] = draw(mask, &mut random);
            }
            v.step().expect("a step");
            trace.extend_from_slice(&v.obs);
            trace.extend_from_slice(&v.infos);
        }
        trace
    };
    assert_eq!(run(1), run(3));
}
