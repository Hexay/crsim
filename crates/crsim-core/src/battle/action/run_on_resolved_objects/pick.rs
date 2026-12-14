//! The resolver's picks: the one best candidate by the strategies in turn, the ranked many and
//! the ties one strategy keeps.

use super::{CLOSEST_TARGET, HIGHEST_CURR_HP, check_strategy_in_step, host_x, host_y};
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::set_indicator_on_target::{Candidate, FURTHEST_TARGET};
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

pub fn pick(
    w: &mut BattleWorld,
    host: EntityRef,
    me: ActionRef,
    mut pool: Vec<Candidate>,
    strategies: &[String],
    action: &str,
    resolver: &str,
) -> Option<Candidate> {
    if pool.is_empty() {
        return None;
    }
    for strategy in strategies {
        let ties = ties(w, host, me, strategy, &pool, action, resolver);
        // A strategy that keeps nothing leaves the pool as it was; one that keeps a single
        // candidate ends the search, the strategies after it not asked.
        if !ties.is_empty() {
            pool = ties;
            if pool.len() == 1 {
                break;
            }
        }
    }
    pool.into_iter().next()
}

#[allow(clippy::too_many_arguments)]
pub fn ranked(
    w: &mut BattleWorld,
    host: EntityRef,
    me: ActionRef,
    pool: &[Candidate],
    strategies: &[String],
    cap: i32,
    action: &str,
    resolver: &str,
) -> Vec<Candidate> {
    let cap = cap as usize;
    let mut left: Vec<Candidate> = pool.to_vec();
    let mut out: Vec<Candidate> = Vec::new();
    let mut k = 0;
    while k < strategies.len() && out.len() < cap && !left.is_empty() {
        while out.len() < cap && !left.is_empty() {
            let ties = ties(w, host, me, &strategies[k], &left, action, resolver);
            if ties.is_empty() {
                break;
            }
            if out.len() + ties.len() <= cap {
                // Removal is by identity; equality is enough as the pool's candidates are distinct entities.
                left.retain(|c| !ties.contains(c));
                out.extend(ties);
                continue;
            }
            if k < strategies.len() - 1 {
                left = ties;
                break;
            }
            let room = cap - out.len();
            out.extend(ties.into_iter().take(room));
            return out;
        }
        k += 1;
    }
    out
}

fn ties(
    w: &mut BattleWorld,
    host: EntityRef,
    me: ActionRef,
    strategy: &str,
    pool: &[Candidate],
    action: &str,
    resolver: &str,
) -> Vec<Candidate> {
    check_strategy_in_step(strategy, action, resolver);
    let mut scores: Vec<i64> = Vec::with_capacity(pool.len());
    for candidate in pool {
        let dx = i64::from(candidate.x(w)) - i64::from(host_x(w, host, me));
        let dy = i64::from(candidate.y(w)) - i64::from(host_y(w, host, me));
        scores.push(match strategy {
            CLOSEST_TARGET => dx * dx + dy * dy,
            HIGHEST_CURR_HP => -i64::from(candidate.current_hit_points(w)),
            FURTHEST_TARGET => -(dx * dx + dy * dy),
            _ => i64::from(candidate.max_hit_points(w)),
        });
    }
    let best = *scores.iter().min().expect("NoSuchElement: No value present");
    let mut ties = Vec::new();
    for (i, candidate) in pool.iter().enumerate() {
        if scores[i] == best {
            ties.push(candidate.clone());
        }
    }
    ties
}
