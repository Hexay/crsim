//! The hide counter of an entity that hides while it does not attack (Tesla): one step per state
//! visit, and the hidden test (exactly at the hide time).

use crate::pathfinding::grid_entity_state;

pub const HIDE_EFFECT: &str = "HideEffect";

pub const APPEAR_EFFECT: &str = "AppearEffect";

#[allow(clippy::too_many_arguments)]
pub fn visit(
    counter: i32,
    state: i32,
    step: i32,
    hides_when_not_attacking: bool,
    hide_time_ms: i32,
    up_time_ms: i32,
    building: bool,
    effects: &mut Vec<String>,
) -> i32 {
    let hide = hides_when_not_attacking
        && state != grid_entity_state::ATTACKING
        && state != grid_entity_state::DEPLOYING;
    if step == 0 {
        return counter;
    }
    let mut start = counter;
    let mut stored = counter;
    let period = hide_time_ms + up_time_ms;
    let mut next = start + step;
    // Coming up from part-way down and past 0: counted again from 0, a whole period on.
    if start < 0 && next >= 0 {
        start = 0;
        next += period;
        stored = 0;
    }
    if next < 0 {
        if !hide {
            return next;
        }
        next = -next;
        stored = (next - step).max(0);
        return going_down(stored, next, period, hide_time_ms, building, effects);
    }
    let mut current = stored;
    let keeps_on = if start < hide_time_ms && current >= 1 {
        hide
    } else {
        true
    };
    if !keeps_on {
        if building && hide_time_ms < next << 1 {
            effects.push(APPEAR_EFFECT.to_string());
        }
        let back = -next;
        // The floor at minus the hide time is the standard game's; it cannot bind when next is 0.
        current = (back - step).max(-hide_time_ms);
        stored = current;
        if next != 0 {
            return back;
        }
    }
    if hide {
        return going_down(stored, next, period, hide_time_ms, building, effects);
    }
    if current == 0 {
        return 0;
    }
    if next <= period {
        return step_counter(stored, next, period, hide_time_ms, building, effects);
    }
    0
}

pub fn hidden(counter: i32, hide_time_ms: i32) -> bool {
    counter == hide_time_ms
}

fn going_down(
    stored: i32,
    next: i32,
    period: i32,
    hide_time_ms: i32,
    building: bool,
    effects: &mut Vec<String>,
) -> i32 {
    if next < hide_time_ms {
        return step_counter(stored, next, period, hide_time_ms, building, effects);
    }
    if stored <= hide_time_ms {
        return hide_time_ms;
    }
    step_counter(stored, next, period, hide_time_ms, building, effects)
}

/// Named so it does not shadow the `step` argument of `visit`.
fn step_counter(
    stored: i32,
    next: i32,
    period: i32,
    hide_time_ms: i32,
    building: bool,
    effects: &mut Vec<String>,
) -> i32 {
    if building {
        if stored == 0 {
            effects.push(HIDE_EFFECT.to_string());
        }
        if stored == hide_time_ms {
            effects.push(APPEAR_EFFECT.to_string());
        }
    }
    let quotient = if period == 0 { 0 } else { next / period };
    next - quotient * period
}
