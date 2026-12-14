//! The hit and the extra hits of a multi-target attack, sent to the sink, and the wind-up reload
//! that follows whether anything landed.

use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::target::targeting_queries::TargetingQueries;
use crate::pathfinding::target::targeting_state::TargetingState;

pub(super) fn apply_hits(
    t: &mut TargetingState,
    queries: &mut impl TargetingQueries,
    burst_delay: i32,
    bursts_now: i32,
) {
    let mut target = t.reference;
    // The entry the index selects may set its own number of targets.
    let multiple = t.config.multiple_targets_at(t.attack_sequence_index);
    let mut index = bursts_now;
    if burst_delay >= 1 {
        #[allow(clippy::int_plus_one)]
        if bursts_now - 1 >= 0 && multiple >= 2 {
            let found = queries.multi_target(t, bursts_now - 1, false);
            target = if found.is_some() {
                found
            } else if t.config.all_targets_hit {
                t.reference
            } else {
                None
            };
        }
    } else {
        index = if multiple < 2 { -1 } else { 0 };
    }
    let extra = if queries.has_buff_component() {
        queries.extra_target_count()
    } else {
        0
    };
    let nothing_landed = queries.hit(t, target, index, extra, index == -1);
    if t.config.load_first_hit && t.globals.load_first_hit_reset_timer_after_attack {
        // Nothing landed: the wind-up stays loaded and only the attack timer is rewound.
        if nothing_landed && t.globals.load_first_hit_keep_loaded_after_discard {
            t.attack_timer_ms = 0;
            t.load_timer_ms = 0;
        } else {
            t.hit_in_progress = false;
            t.hit_in_progress_without_reference = false;
            t.burst_progress_ms = 0;
            t.attack_timer_ms = 0;
            t.load_timer_ms = t.config.load_time;
            t.attack_resume_flag = false;
            t.target_lost_timer_ms = 0;
            t.resume_delay_ms = 0;
            t.resume_delay_elapsed_ms = 0;
        }
    }
    if multiple >= 2 && t.config.burst == 0 {
        // A remembering entry lists the starting reference, then every further target once; the
        // list replaces the remembered one after the step's last hit.
        let remembers = t.config.remembers_targets_at(t.attack_sequence_index);
        let mut reached: Vec<i32> = Vec::new();
        if remembers && let Some(target) = target {
            reached.push(queries.view(target).id(queries));
        }
        let unique = t.config.unique_multiple_targets;
        let mut remaining: Option<Vec<EntityRef>> = if unique {
            Some(queries.unique_multi_targets())
        } else {
            None
        };
        let last = multiple - 1;
        let mut i = 0;
        loop {
            i += 1;
            let found = queries.multi_target(t, i - 1, remaining.is_some());
            let mut hit_target = found;
            if found.is_none() {
                hit_target = if t.config.all_targets_hit {
                    t.reference
                } else {
                    None
                };
            }
            if let Some(hit_target) = hit_target {
                queries.hit(t, Some(hit_target), i, extra, i == last);
                if remembers {
                    let id = queries.view(hit_target).id(queries);
                    if !reached.contains(&id) {
                        reached.push(id);
                    }
                }
                if let Some(remaining) = remaining.as_mut()
                    && !remaining.is_empty()
                    && let Some(k) = remaining.iter().position(|&r| r == hit_target)
                {
                    let swapped = remaining[remaining.len() - 1];
                    remaining[k] = swapped;
                    remaining.pop();
                }
            }
            if i == last {
                break;
            }
        }
        if remembers {
            t.remembered_target_ids.clear();
            t.remembered_target_ids.extend(reached);
        }
    }
}
