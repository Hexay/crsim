//! Starting a pushback: the request's gates, and the setter that aims the movement component's
//! pushback (cap, separation, budget as a triangular sum of 25s, target) for the pushback visit.

use super::movement_state::MovementState;
use super::pushback_queries::PushbackQueries;
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::grid_entity_state;
use crate::pathfinding::math::fixed_math;

pub const MAX_PUSHBACK_LENGTH: i32 = 40_000;

const BUDGET_STEP: i32 = 25;

/// Returns 1 when the setter ran, else 0.
#[allow(clippy::too_many_arguments)]
pub fn request<W: GridEntities + ?Sized, Q: PushbackQueries + ?Sized>(
    m: &mut MovementState,
    w: &W,
    owner: EntityRef,
    queries: &mut Q,
    x: i32,
    y: i32,
    distance: i32,
    lift_gates: bool,
    attack: bool,
    subtract: bool,
    keep_longer: bool,
    even_if_hidden: bool,
) -> i32 {
    if m.pushback_in_flight != 0 && !keep_longer {
        return 0;
    }
    if queries.ignores_pushback() && !lift_gates {
        return 0;
    }
    if queries.buff_refuses_pushback() && !lift_gates {
        return 0;
    }
    let o = w.grid(owner);
    if (o.flags & o.flag_bits.no_pushback()) != 0 && !lift_gates {
        return 0;
    }
    if queries.hidden() && !even_if_hidden {
        return 0;
    }
    if w.grid(owner).state == grid_entity_state::FOLLOWING_REMOVED_BUILDING && !lift_gates {
        return 0;
    }
    set(
        m,
        w,
        owner,
        queries,
        x,
        y,
        distance,
        attack,
        subtract,
        keep_longer,
    );
    1
}

#[allow(clippy::too_many_arguments)]
pub fn set<W: GridEntities + ?Sized, Q: PushbackQueries + ?Sized>(
    m: &mut MovementState,
    w: &W,
    owner: EntityRef,
    queries: &mut Q,
    x: i32,
    y: i32,
    mut distance: i32,
    attack: bool,
    subtract: bool,
    keep_longer: bool,
) {
    let o = w.grid(owner);
    let mut dx = o.x - x;
    let dy = o.y - y;
    let mut length = fixed_math::isqrt(dx * dx + dy * dy);
    if length == 0 {
        length = 1;
        dx = if (o.id & 1) != 0 { -1 } else { 1 };
    }
    let cap = queries.max_pushback_length();
    if subtract {
        let left = distance - length;
        distance = if left > 0 { left.min(cap) } else { 0 };
    } else {
        distance = distance.min(cap);
    }
    if m.pushback_in_flight != 0 && keep_longer && distance < m.pushback_budget {
        return;
    }
    if queries.dash_windup_ms() > 0 {
        queries.resume_dash_windup();
    }
    m.attack_pushback = if attack { 1 } else { 0 };
    m.target_x = o.x;
    m.target_y = o.y;
    if length >= 1 && distance >= 1 {
        let mut step = 0;
        let mut total = 0;
        loop {
            step += BUDGET_STEP;
            total += step;
            if total >= distance {
                break;
            }
        }
        m.pushback_budget = step;
        m.target_x += distance * dx / length;
        m.target_y += distance * dy / length;
        m.pushback_in_flight = 1;
    } else {
        m.pushback_in_flight = 0;
        m.attack_pushback = 0;
    }
}
