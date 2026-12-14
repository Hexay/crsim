//! Gumbel root selection (Danihelka et al., ICLR 2022): Gumbel-top-m without replacement, sequential halving,
//! and the improved policy softmax(logits + sigma(completed Q)).

use crsim_bot::rng::Rng;

#[derive(Clone, Copy, Debug)]
pub struct Sigma {
    pub c_visit: f64,
    pub c_scale: f64,
}

impl Default for Sigma {
    fn default() -> Self {
        Sigma { c_visit: 50.0, c_scale: 1.0 }
    }
}

impl Sigma {
    /// `q` in [-1, 1] (a value), mapped to [0, 1] first as the paper's normalised Q.
    pub fn of(&self, q: f64, max_visits: u32) -> f64 {
        (self.c_visit + max_visits as f64) * self.c_scale * (q + 1.0) / 2.0
    }
}

pub fn gumbel(rng: &mut Rng) -> f64 {
    let u = rng.unit().clamp(1e-12, 1.0 - 1e-12);
    -(-u.ln()).ln()
}

/// Log-softmax over the legal entries; illegal ones are -inf.
pub fn log_softmax(logits: &[f32], legal: &[bool]) -> Vec<f64> {
    let max = logits.iter().zip(legal).filter(|(_, l)| **l).map(|(&x, _)| x as f64).fold(f64::NEG_INFINITY, f64::max);
    let sum: f64 = logits.iter().zip(legal).filter(|(_, l)| **l).map(|(&x, _)| (x as f64 - max).exp()).sum();
    let log_z = max + sum.ln();
    logits.iter().zip(legal).map(|(&x, &l)| if l { x as f64 - log_z } else { f64::NEG_INFINITY }).collect()
}

/// The `m` legal actions of highest `score`, best first (ties by lower index: a stable sort).
pub fn top(score: &[f64], legal: &[bool], m: usize) -> Vec<usize> {
    let mut order: Vec<usize> = (0..score.len()).filter(|&a| legal[a]).collect();
    order.sort_by(|&a, &b| score[b].total_cmp(&score[a]));
    order.truncate(m);
    order
}

/// Sequential halving's phase count for `m` candidates.
pub fn phases(m: usize) -> usize {
    if m <= 1 { 0 } else { (usize::BITS - (m - 1).leading_zeros()) as usize }
}

/// Simulations each of `k` remaining candidates gets in one of `phases` phases of an `n`-simulation budget.
pub fn sims_per_candidate(n: usize, phases: usize, k: usize) -> usize {
    (n / (phases.max(1) * k.max(1))).max(1)
}

/// The value of unvisited actions (the paper's v_mix): the root value mixed with the prior-weighted mean Q.
pub fn v_mix(root_value: f64, log_prior: &[f64], q: &[f64], visits: &[u32]) -> f64 {
    let total: u32 = visits.iter().sum();
    if total == 0 {
        return root_value;
    }
    let (mut pi_sum, mut pi_q) = (0.0, 0.0);
    for a in 0..q.len() {
        if visits[a] > 0 {
            let p = log_prior[a].exp();
            pi_sum += p;
            pi_q += p * q[a];
        }
    }
    let mixed = if pi_sum > 0.0 { pi_q / pi_sum } else { 0.0 };
    (root_value + total as f64 * mixed) / (1.0 + total as f64)
}

/// softmax(log_prior + sigma(completed Q)) over the legal actions, 0 on the others.
pub fn improved_policy(log_prior: &[f64], legal: &[bool], q: &[f64], visits: &[u32], root_value: f64, sigma: Sigma) -> Vec<f32> {
    let mix = v_mix(root_value, log_prior, q, visits);
    let max_n = visits.iter().copied().max().unwrap_or(0);
    let z: Vec<f64> = (0..q.len())
        .map(|a| {
            if !legal[a] {
                return f64::NEG_INFINITY;
            }
            let completed = if visits[a] > 0 { q[a] } else { mix };
            log_prior[a] + sigma.of(completed, max_n)
        })
        .collect();
    let max = z.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let e: Vec<f64> = z.iter().map(|&x| if x.is_finite() { (x - max).exp() } else { 0.0 }).collect();
    let sum: f64 = e.iter().sum();
    e.iter().map(|&x| (x / sum) as f32).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phase_counts() {
        assert_eq!([phases(1), phases(2), phases(3), phases(4), phases(8), phases(16)], [0, 1, 2, 2, 3, 4]);
    }

    #[test]
    fn halving_budget_stays_within_n() {
        for m in [2usize, 4, 8, 16] {
            // Below m x phases every candidate still gets one visit a phase, so the budget is exceeded.
            for n in [m * phases(m), 32, 64, 200].into_iter().filter(|&n| n >= m * phases(m)) {
                let (p, mut k, mut used) = (phases(m), m, 0);
                for _ in 0..p {
                    used += k * sims_per_candidate(n, p, k);
                    k = k.div_ceil(2);
                }
                assert!(used <= n, "m {m} n {n} used {used}");
                assert_eq!(k, 1);
            }
        }
    }

    #[test]
    fn improved_policy_is_a_distribution_on_legal() {
        let legal = [true, false, true, true];
        let lp = log_softmax(&[0.0, 5.0, 1.0, -1.0], &legal);
        let pi = improved_policy(&lp, &legal, &[0.5, 0.0, -0.5, 0.0], &[3, 0, 3, 0], 0.0, Sigma::default());
        assert!((pi.iter().sum::<f32>() - 1.0).abs() < 1e-5);
        assert_eq!(pi[1], 0.0);
        assert!(pi[0] > pi[2], "a better Q outweighs a better prior");
    }
}
