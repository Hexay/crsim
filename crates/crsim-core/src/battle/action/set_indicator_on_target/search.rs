//! The mark run's search: the pool by the strategies in turn and the ties one strategy keeps.

use super::{
    Candidate, FURTHEST_TARGET, LOWEST_MAX_HP, SetIndicatorOnTargetColumns, SetIndicatorOnTargetRun,
    host_candidates, host_x, host_y, mark, mark_tree,
};
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

impl SetIndicatorOnTargetRun {
    pub fn search(
        &mut self,
        w: &mut BattleWorld,
        holder: EntityRef,
        serial: u32,
        columns: &SetIndicatorOnTargetColumns,
    ) -> Option<Candidate> {
        let (action, _) = mark_tree(w, holder, serial);
        let mut pool = host_candidates(w, self.host, action, &columns.filter);
        if pool.is_empty() {
            return None;
        }
        for strategy in &columns.strategies {
            let ties = self.ties(w, holder, serial, strategy, &pool);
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

    pub fn ties(
        &self,
        w: &mut BattleWorld,
        holder: EntityRef,
        serial: u32,
        strategy: &str,
        pool: &[Candidate],
    ) -> Vec<Candidate> {
        let mut scores: Vec<i64> = Vec::with_capacity(pool.len());
        for candidate in pool {
            scores.push(match strategy {
                LOWEST_MAX_HP => i64::from(candidate.max_hit_points(w)),
                FURTHEST_TARGET => {
                    let dx = i64::from(candidate.x(w)) - i64::from(host_x(w, self.host));
                    let dy = i64::from(candidate.y(w)) - i64::from(host_y(w, self.host));
                    -(dx * dx + dy * dy)
                }
                _ => {
                    let (action, tree) = mark_tree(w, holder, serial);
                    let mark = mark(&tree, action);
                    crate::refuse!(
                        "{} resolves through {} by {strategy}, which is not modelled",
                        mark.row.name,
                        mark.columns.resolver
                    )
                }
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
}
