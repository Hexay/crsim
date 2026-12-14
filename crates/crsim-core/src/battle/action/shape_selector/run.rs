//! `ShapeSelector.Run`: the due ticks, the one query a step, the pick, the schedules and the
//! finish with its finishing action.

use std::sync::Arc;

use super::{Columns, ShapeSelector, Step};
use crate::battle::action::action_instance as instance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::battle_action::{Action, ActionTree};
use crate::battle::action::shape_selector_host as host_fns;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

/// `ShapeSelector.Run`.
#[derive(Clone, Debug, Default)]
pub struct ShapeSelectorRun {
    /// The `ShapeSelectorHost`: the owner.
    pub host: EntityRef,
    /// The holder that listed the run (its owner).
    pub owner: EntityRef,
    pub due: Vec<i32>,
    pub hit: Vec<i32>,
}

/// The run's ShapeSelector (`ShapeSelector.this`) and the tree that holds it.
fn selector_tree(w: &mut BattleWorld, holder: EntityRef, serial: u32) -> (ActionRef, Arc<ActionTree>) {
    let action = instance::action(w, holder, serial);
    (action, w.tree(action.tree))
}

fn selector(tree: &ActionTree, action: ActionRef) -> &ShapeSelector {
    let Action::ShapeSelector(selector) = tree.get(tree.resolve(action.id)) else {
        unreachable!("a ShapeSelector run's action is a ShapeSelector")
    };
    selector
}

impl ShapeSelectorRun {
    pub fn new(host: EntityRef, owner: EntityRef) -> Self {
        ShapeSelectorRun { host, owner, due: Vec::new(), hit: Vec::new() }
    }

    pub fn finish(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        if instance::listed(w, holder, serial).finished {
            return;
        }
        instance::finish_base(w, holder, serial);
        let (action, tree) = selector_tree(w, holder, serial);
        if let Some(on_finished) = &selector(&tree, action).columns.on_finished_action {
            let context = instance::context(w, holder, serial);
            host_fns::schedule_on_owner(w, self.host, on_finished, Some(self.owner), context);
        }
    }

    pub fn stop(&mut self, _w: &mut BattleWorld, _holder: EntityRef, _serial: u32) {}

    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let (action, tree) = selector_tree(w, holder, serial);
        let columns = &selector(&tree, action).columns;
        // A step while the owner carries a pause tag does nothing at all.
        if columns.pause_tags != 0 && (columns.pause_tags & host_fns::owner_tags(w, self.host)) != 0 {
            return;
        }
        let due_before = self.due.clone();
        let hit_before = self.hit.clone();
        let mut found: Option<Vec<i32>> = None;
        let mut scores: Vec<[i32; 2]> = Vec::new();
        let mut chosen: Vec<[i32; 2]> = Vec::new();
        let mut none: Vec<i32> = Vec::new();
        let now = host_fns::tick(w, self.host);
        // The latest due tick other than this one.
        let mut later = 0;
        let mut i = 0usize;
        while i < self.due.len() {
            let tick = self.due[i];
            if columns.wait_for_target {
                // A waiting entry is due from its tick on.
                if now < tick {
                    i += 1;
                    continue;
                }
            } else if tick != now {
                later = later.max(tick);
                i += 1;
                continue;
            }
            if found.is_none() {
                let mut collected =
                    host_fns::collect(w, self.host, columns.shape_radius, &columns.target_filter);
                if columns.check_origin {
                    collected = self.within_by_centre(w, columns, collected);
                }
                if collected.is_empty() {
                    // An empty circle ends the step before the finish's test.
                    let step = Step {
                        found: collected,
                        scores,
                        chosen,
                        none,
                        empty: true,
                        finished: false,
                        due_before,
                        hit: hit_before.clone(),
                        hit_before,
                    };
                    host_fns::selector_stepped(w, self.host, action, &step);
                    return;
                }
                found = Some(collected);
            }
            let Some(best) = self.choose(w, columns, found.as_deref().unwrap_or_default(), &mut scores)
            else {
                none.push(i as i32);
                i += 1;
                continue;
            };
            chosen.push([i as i32, best]);
            // The actions on the owner take the pick as their cause, or the owner under its flag.
            let self_cause = if columns.parent_as_instigator_for_self_actions {
                self.owner
            } else {
                host_fns::holder(w, self.host, best)
            };
            if let Some(on_self) = &columns.action_on_self {
                let context = instance::context(w, holder, serial);
                host_fns::schedule_on_owner(w, self.host, on_self, Some(self_cause), context);
            }
            if let Some(on_side) = self.side_action(w, columns, best) {
                let context = instance::context(w, holder, serial);
                host_fns::schedule_on_owner(w, self.host, on_side, Some(self_cause), context);
            }
            let context = instance::context(w, holder, serial);
            host_fns::schedule(w, self.host, best, &columns.actions[i], Some(self.owner), context);
            if columns.once_per_target {
                self.hit.push(best);
            }
            if columns.wait_for_target {
                // The entry picked: swapped with the last one and dropped, the same index again.
                let last = self.due[self.due.len() - 1];
                self.due[i] = last;
                self.due.pop();
                continue;
            }
            i += 1;
        }
        let finishing = self.due.is_empty() || (!columns.wait_for_target && later < now);
        if finishing {
            self.finish(w, holder, serial);
        }
        if found.is_some() || finishing {
            let step = Step {
                found: found.unwrap_or_default(),
                scores,
                chosen,
                none,
                empty: false,
                finished: finishing,
                due_before,
                hit_before,
                hit: self.hit.clone(),
            };
            host_fns::selector_stepped(w, self.host, action, &step);
        }
    }

    fn side_action<'c>(&self, w: &mut BattleWorld, columns: &'c Columns, pick: i32) -> Option<&'c str> {
        if columns.action_on_self_left.is_none() && columns.action_on_self_right.is_none() {
            return None;
        }
        let side = host_fns::owner_side(w, self.host);
        // Gotcha: 2v2 sides 2/3 pick by team; the raw side would give them no action.
        let side = if (2..=3).contains(&side) { side & 1 } else { side };
        let pick_below = host_fns::owner_x(w, self.host) > host_fns::x(w, self.host, pick);
        let (left, right) =
            (columns.action_on_self_left.as_deref(), columns.action_on_self_right.as_deref());
        if pick_below {
            return if side == 1 {
                left
            } else if side == 0 {
                right
            } else {
                None
            };
        }
        if side == 0 {
            left
        } else if side == 1 {
            right
        } else {
            None
        }
    }

    fn within_by_centre(&self, w: &mut BattleWorld, columns: &Columns, found: Vec<i32>) -> Vec<i32> {
        let radius = columns.shape_radius;
        let mut kept = Vec::new();
        for id in found {
            let dx = host_fns::x(w, self.host, id) - host_fns::owner_x(w, self.host);
            let dy = host_fns::y(w, self.host, id) - host_fns::owner_y(w, self.host);
            let squared = dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy));
            if (squared as u32) <= (radius.wrapping_mul(radius) as u32) {
                kept.push(id);
            }
        }
        kept
    }

    fn choose(
        &self,
        w: &mut BattleWorld,
        columns: &Columns,
        found: &[i32],
        scores: &mut Vec<[i32; 2]>,
    ) -> Option<i32> {
        let mut best: Option<i32> = None;
        let mut best_score = 0;
        for &id in found {
            if self.hit.contains(&id) {
                continue;
            }
            let score = host_fns::score(w, self.host, id, columns.target_selection_mode);
            scores.push([id, score]);
            if score > best_score {
                best = Some(id);
                best_score = score;
            } else if score == best_score && best.is_none_or(|b| b >= id) {
                best = Some(id);
            }
        }
        best
    }
}
