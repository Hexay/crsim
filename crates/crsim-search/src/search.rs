//! Batched Gumbel root search: many roots at once, every leaf of a phase in one evaluator call
//! (simulations: `sim`).

use crsim_bot::rng::Rng;

use crate::actions::{self, ENV_ACTIONS, JOINT, Joint, OBS_INTS};
use crate::env::SearchEnv;
use crate::evaluator::{Batch, Evaluator, Output};
use crate::gumbel::{self, Sigma};
use crate::sim::{leaf_values, run_parallel, simulate};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rollout {
    /// The env's scripted policy (`rollout_action`) for both seats.
    Scripted,
    /// Both seats wait.
    Wait,
}

#[derive(Clone, Copy, Debug)]
pub struct SearchConfig {
    /// Candidates sampled at the root (m).
    pub sampled: usize,
    /// Simulation budget per root (n).
    pub simulations: usize,
    /// Rollout length in decisions.
    pub horizon: i32,
    pub threads: usize,
    pub seed: u64,
    pub sigma: Sigma,
    /// Added to the prior logit of the scripted policy's action (useful without a net).
    pub heuristic_boost: f32,
    pub determinize: bool,
    pub rollout: Rollout,
}

impl Default for SearchConfig {
    fn default() -> Self {
        SearchConfig {
            sampled: 8,
            simulations: 32,
            horizon: 16,
            threads: 1,
            seed: 0,
            sigma: Sigma::default(),
            heuristic_boost: 0.0,
            determinize: true,
            rollout: Rollout::Scripted,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Candidate {
    pub joint: usize,
    pub log_prior: f64,
    pub gumbel: f64,
    pub q: f64,
    pub visits: u32,
}

#[derive(Clone, Debug)]
pub struct SearchResult {
    pub joint: usize,
    /// The env action to give now; a wait holds `wait_decisions` decisions.
    pub env_action: i32,
    pub wait_decisions: i32,
    /// The improved policy over all `JOINT` actions (0 on illegal ones): the distillation target.
    pub policy: Vec<f32>,
    pub root_value: f32,
    pub candidates: Vec<Candidate>,
    pub simulations: usize,
}

/// SplitMix64 over the parts: a seed per (search, root, phase, candidate, simulation).
pub fn mix(parts: &[u64]) -> u64 {
    let mut r = Rng::new(0x5EA2_C4ED);
    let mut h = r.next_u64();
    for &p in parts {
        r = Rng::new(h ^ p);
        h = r.next_u64();
    }
    h
}

/// Searches every root for its seat; results in root order, identical for any `cfg.threads`.
pub fn search<E: SearchEnv>(roots: &[E], seats: &[i32], ev: &mut dyn Evaluator, cfg: &SearchConfig) -> Vec<SearchResult> {
    assert_eq!(roots.len(), seats.len());
    let mut states: Vec<RootState> = root_states(roots, seats, ev, cfg);
    let max_phases = states.iter().map(|s| gumbel::phases(s.cands.len())).max().unwrap_or(0);
    let observe = ev.has_value();
    for phase in 0..max_phases {
        let jobs = phase_jobs(&states, phase, cfg);
        let leaves = run_parallel(&jobs, cfg.threads, |j| simulate(&roots[j.root], seats[j.root], j.joint, j.seed, cfg, observe));
        let values = leaf_values(leaves, ev);
        for (job, v) in jobs.iter().zip(values) {
            let s = &mut states[job.root];
            s.simulations += 1;
            let c = &mut s.cands[job.cand];
            c.q = (c.q * c.visits as f64 + v as f64) / (c.visits + 1) as f64;
            c.visits += 1;
        }
        for s in states.iter_mut().filter(|s| phase < gumbel::phases(s.cands.len())) {
            s.halve(cfg.sigma);
        }
    }
    states.into_iter().map(|s| s.finish(cfg.sigma)).collect()
}

struct RootState {
    log_prior: Vec<f64>,
    legal: Vec<bool>,
    root_value: f64,
    cands: Vec<Candidate>,
    /// Indices into `cands` still in the halving, best first.
    remaining: Vec<usize>,
    simulations: usize,
}

impl RootState {
    fn score(&self, c: &Candidate, max_n: u32, sigma: Sigma) -> f64 {
        let s = if c.visits > 0 { sigma.of(c.q, max_n) } else { 0.0 };
        c.gumbel + c.log_prior + s
    }

    fn ranked(&self, sigma: Sigma) -> Vec<usize> {
        let max_n = self.cands.iter().map(|c| c.visits).max().unwrap_or(0);
        let mut order = self.remaining.clone();
        order.sort_by(|&a, &b| self.score(&self.cands[b], max_n, sigma).total_cmp(&self.score(&self.cands[a], max_n, sigma)));
        order
    }

    fn halve(&mut self, sigma: Sigma) {
        let mut order = self.ranked(sigma);
        order.truncate(order.len().div_ceil(2));
        self.remaining = order;
    }

    fn finish(self, sigma: Sigma) -> SearchResult {
        let best = self.cands[self.ranked(sigma)[0]].joint;
        let mut q = vec![0.0; JOINT];
        let mut visits = vec![0u32; JOINT];
        for c in &self.cands {
            q[c.joint] = c.q;
            visits[c.joint] = c.visits;
        }
        let policy = gumbel::improved_policy(&self.log_prior, &self.legal, &q, &visits, self.root_value, sigma);
        let wait_decisions = match actions::decode(best) {
            Joint::Wait { decisions } => decisions,
            _ => 0,
        };
        SearchResult {
            joint: best,
            env_action: actions::env_action(best),
            wait_decisions,
            policy,
            root_value: self.root_value as f32,
            candidates: self.cands,
            simulations: self.simulations,
        }
    }
}

fn root_states<E: SearchEnv>(roots: &[E], seats: &[i32], ev: &mut dyn Evaluator, cfg: &SearchConfig) -> Vec<RootState> {
    let mut batch = Batch::default();
    let (mut obs, mut mask) = (vec![0; OBS_INTS], vec![0; ENV_ACTIONS]);
    for (env, &seat) in roots.iter().zip(seats) {
        env.observe(seat, &mut obs);
        env.mask(seat, &mut mask);
        batch.push(&obs, &mask);
    }
    let mut out = Output::default();
    out.resize(batch.len);
    if batch.len > 0 {
        ev.evaluate(&batch, &mut out);
    }
    (0..roots.len())
        .map(|r| {
            let mut legal = vec![false; JOINT];
            actions::joint_mask(&batch.masks[r * ENV_ACTIONS..(r + 1) * ENV_ACTIONS], &mut legal);
            let mut logits = out.logits_of(r).to_vec();
            let mut probe = roots[r].clone();
            if cfg.heuristic_boost != 0.0 {
                logits[actions::joint_of_env(probe.rollout_action(seats[r]))] += cfg.heuristic_boost;
            }
            let root_value = if ev.has_value() { out.values[r] as f64 } else { probe.fallback_value(seats[r]) as f64 };
            let log_prior = gumbel::log_softmax(&logits, &legal);
            let mut rng = Rng::new(mix(&[cfg.seed, r as u64]));
            let g: Vec<f64> = (0..JOINT).map(|_| gumbel::gumbel(&mut rng)).collect();
            let score: Vec<f64> = (0..JOINT).map(|a| g[a] + log_prior[a]).collect();
            let cands: Vec<Candidate> = gumbel::top(&score, &legal, cfg.sampled.max(1))
                .into_iter()
                .map(|a| Candidate { joint: a, log_prior: log_prior[a], gumbel: g[a], q: 0.0, visits: 0 })
                .collect();
            let remaining = (0..cands.len()).collect();
            RootState { log_prior, legal, root_value, cands, remaining, simulations: 0 }
        })
        .collect()
}

struct Job {
    root: usize,
    cand: usize,
    joint: usize,
    seed: u64,
}

fn phase_jobs(states: &[RootState], phase: usize, cfg: &SearchConfig) -> Vec<Job> {
    let mut jobs = Vec::new();
    for (r, s) in states.iter().enumerate() {
        let phases = gumbel::phases(s.cands.len());
        if phase >= phases {
            continue;
        }
        let per = gumbel::sims_per_candidate(cfg.simulations, phases, s.remaining.len());
        for &c in &s.remaining {
            let joint = s.cands[c].joint;
            for k in 0..per {
                let seed = mix(&[cfg.seed, r as u64, phase as u64, joint as u64, k as u64]);
                jobs.push(Job { root: r, cand: c, joint, seed });
            }
        }
    }
    jobs
}

