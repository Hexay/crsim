//! One simulation of the search and the batched scoring of a phase's leaves.

use std::sync::atomic::{AtomicUsize, Ordering};

use crate::actions::{self, ENV_ACTIONS, Joint, OBS_INTS};
use crate::env::SearchEnv;
use crate::evaluator::{Batch, Evaluator, Output};
use crate::search::{Rollout, SearchConfig};

pub(crate) enum Leaf {
    Value(f32),
    Observed(Vec<i32>, Vec<u8>),
}

/// Runs `f` over `jobs` on `threads` workers; results in job order whatever the scheduling.
pub(crate) fn run_parallel<J: Sync, T: Send>(jobs: &[J], threads: usize, f: impl Fn(&J) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let mut out: Vec<(usize, T)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads.clamp(1, jobs.len().max(1)))
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(job) = jobs.get(i) else { return done };
                        done.push((i, f(job)));
                    }
                })
            })
            .collect();
        workers.into_iter().flat_map(|w| w.join().expect("search worker")).collect()
    });
    out.sort_by_key(|(i, _)| *i);
    out.into_iter().map(|(_, t)| t).collect()
}

/// Forks the root, determinizes it, gives `joint` (a wait holds its decisions), rolls both seats on for the
/// horizon and returns the terminal value, the hand evaluation, or the leaf to observe when a net scores it.
pub(crate) fn simulate<E: SearchEnv>(root: &E, seat: i32, joint: usize, seed: u64, cfg: &SearchConfig, observe: bool) -> Leaf {
    let mut env = root.clone();
    if cfg.determinize {
        env.determinize(seat, seed);
    }
    let waits = match actions::decode(joint) {
        Joint::Wait { decisions } => decisions,
        _ => 0,
    };
    let rollout = |env: &mut E, s: i32| if cfg.rollout == Rollout::Scripted { env.rollout_action(s) } else { 0 };
    for d in 0..cfg.horizon.max(1) {
        if let Some(v) = env.terminal(seat) {
            return Leaf::Value(v);
        }
        let ours = if d == 0 && waits == 0 { actions::env_action(joint) } else if d < waits { 0 } else { rollout(&mut env, seat) };
        let theirs = rollout(&mut env, 1 - seat);
        env.apply(seat, ours);
        env.apply(1 - seat, theirs);
        env.step_decision();
    }
    if let Some(v) = env.terminal(seat) {
        return Leaf::Value(v);
    }
    if !observe {
        return Leaf::Value(env.fallback_value(seat));
    }
    let (mut obs, mut mask) = (vec![0; OBS_INTS], vec![0; ENV_ACTIONS]);
    env.observe(seat, &mut obs);
    env.mask(seat, &mut mask);
    Leaf::Observed(obs, mask)
}

/// Every leaf's value; the observed ones in one evaluator call.
pub(crate) fn leaf_values(leaves: Vec<Leaf>, ev: &mut dyn Evaluator) -> Vec<f32> {
    let mut batch = Batch::default();
    let mut slots = Vec::with_capacity(leaves.len());
    for leaf in &leaves {
        slots.push(match leaf {
            Leaf::Value(_) => None,
            Leaf::Observed(o, m) => Some(batch.push(o, m)),
        });
    }
    let mut out = Output::default();
    out.resize(batch.len);
    if batch.len > 0 {
        ev.evaluate(&batch, &mut out);
    }
    leaves
        .iter()
        .zip(slots)
        .map(|(leaf, slot)| match (leaf, slot) {
            (Leaf::Value(v), _) => *v,
            (_, Some(i)) => out.values[i].clamp(-1.0, 1.0),
            _ => unreachable!("an observed leaf has a batch slot"),
        })
        .collect()
}
