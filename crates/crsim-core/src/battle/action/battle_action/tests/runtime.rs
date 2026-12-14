//! ActionRuntimeTest's scheduling cases: the millisecond boundary, the phases, the gates, the next
//! action both ways and the pending pass's order (the run cases are in runs.rs).

use super::*;
use crate::battle::action::action_holder::{end_of_tick, pending_pass};
use crate::battle::action::battle_action::ANY_PHASE;
use crate::battle::action::battle_action::probe::take;
use crate::battle::action::functions::IntSupplier;

#[test]
fn a_zero_delay_runs_now_a_delay_queues_its_ticks_49_ms_included() {
    let mut w = world();
    let mut t = ActionTree::default();
    let now = row(&mut t, "now", |_| {});
    let later = row(&mut t, "later", |p| p.row.delay_ms = 500);
    let tr = adopt(&mut w, t);
    let h = runtime_holder(&mut w);

    schedule(&mut w, h, at(tr, now));
    assert_eq!(take(), strs(&["perform now", "scheduled now"]), "a zero delay runs immediately");
    assert!(queue(&w, h).is_empty());

    schedule(&mut w, h, at(tr, later));
    assert_eq!(take(), strs(&["scheduled later"]));
    assert_eq!(queue(&w, h), strs(&["later 10"]), "500 ms is 10 ticks");

    let h2 = runtime_holder(&mut w);
    action_holder::schedule_immediate(&mut w, h2, at(tr, later), 150, true);
    assert_eq!(queue(&w, h2), strs(&["later 3"]), "the caller's delay wins over the row's");
    let h3 = runtime_holder(&mut w);
    action_holder::schedule_immediate(&mut w, h3, at(tr, later), 0, true);
    assert!(queue(&w, h3).is_empty(), "a caller delay of zero runs now");
    take();

    let h4 = runtime_holder(&mut w);
    action_holder::schedule_immediate(&mut w, h4, at(tr, later), 49, true);
    assert_eq!(queue(&w, h4), strs(&["later 0"]), "49 ms queues with zero ticks left");
    take();
    pending_pass(&mut w, h4, 1);
    assert_eq!(take(), strs(&["perform later"]), "and runs on the next pending pass");
}

#[test]
fn a_pending_pass_takes_only_its_own_phases_due_entries() {
    let mut w = world();
    let mut t = ActionTree::default();
    let rows: Vec<ActionId> = (1..=3)
        .map(|phase| {
            row(&mut t, &format!("phase{phase}"), |p| {
                p.row.delay_ms = 100;
                p.row.phase = phase;
            })
        })
        .collect();
    let any = row(&mut t, "any", |p| p.row.phase = ANY_PHASE);
    let tr = adopt(&mut w, t);
    let h = runtime_holder(&mut w);
    for id in &rows {
        schedule(&mut w, h, at(tr, *id));
    }
    take();
    assert_eq!(queue(&w, h), strs(&["phase1 2", "phase2 2", "phase3 2"]));
    for _ in 0..2 {
        for phase in 1..=3 {
            pending_pass(&mut w, h, phase);
        }
        assert!(take().is_empty(), "nothing runs while the delay is above zero");
        end_of_tick(&mut w, h);
    }
    assert_eq!(queue(&w, h), strs(&["phase1 0", "phase2 0", "phase3 0"]));
    pending_pass(&mut w, h, 1);
    assert_eq!(take(), strs(&["perform phase1"]));
    pending_pass(&mut w, h, 3);
    assert_eq!(take(), strs(&["perform phase3"]));
    pending_pass(&mut w, h, 2);
    assert_eq!(take(), strs(&["perform phase2"]));
    assert!(queue(&w, h).is_empty());

    let h2 = runtime_holder(&mut w);
    action_holder::schedule_immediate(&mut w, h2, at(tr, any), 50, true);
    take();
    end_of_tick(&mut w, h2);
    pending_pass(&mut w, h2, 3);
    assert_eq!(take(), strs(&["perform any"]), "phase 0 is taken by phase 3");
    action_holder::schedule_immediate(&mut w, h2, at(tr, any), 50, true);
    take();
    end_of_tick(&mut w, h2);
    pending_pass(&mut w, h2, 1);
    assert_eq!(take(), strs(&["perform any"]), "and by phase 1");
}

#[test]
fn a_paused_entry_counts_past_zero_a_false_execute_gate_drops_the_run() {
    let mut w = world();
    let mut t = ActionTree::default();
    let paused = row(&mut t, "paused", |p| {
        p.row.delay_ms = 100;
        p.row.paused_if = Some(IntSupplier::Const(1));
    });
    let running_row = row(&mut t, "running", |p| {
        p.row.delay_ms = 100;
        p.row.paused_if = Some(IntSupplier::Const(0));
    });
    let blocked = row(&mut t, "blocked", |p| p.row.execute_if = Some(IntSupplier::Const(0)));
    let allowed = row(&mut t, "allowed", |p| p.row.execute_if = Some(IntSupplier::Const(1)));
    let tr = adopt(&mut w, t);
    let h = runtime_holder(&mut w);
    schedule(&mut w, h, at(tr, paused));
    schedule(&mut w, h, at(tr, running_row));
    take();
    end_of_tick(&mut w, h);
    end_of_tick(&mut w, h);
    pending_pass(&mut w, h, 1);
    assert_eq!(take(), strs(&["perform running"]));
    assert_eq!(queue(&w, h), strs(&["paused 0"]));
    end_of_tick(&mut w, h);
    end_of_tick(&mut w, h);
    assert_eq!(queue(&w, h), strs(&["paused -2"]), "no floor");

    let h2 = runtime_holder(&mut w);
    schedule(&mut w, h2, at(tr, blocked));
    assert_eq!(take(), strs(&["scheduled blocked"]));
    schedule(&mut w, h2, at(tr, allowed));
    assert_eq!(take(), strs(&["perform allowed", "scheduled allowed"]));
}

#[test]
fn the_next_action_starts_after_the_run_with_the_wait_set_alongside_without() {
    let mut w = world();
    let mut t = ActionTree::default();
    let tail = row(&mut t, "tail", |p| p.row.delay_ms = 100);
    let head_wait = row(&mut t, "head_wait", |p| {
        p.row.next_action = Some(tail);
        p.row.next_action_wait = true;
    });
    let head = row(&mut t, "head", |p| p.row.next_action = Some(tail));
    let tr = adopt(&mut w, t);
    let h = runtime_holder(&mut w);
    action_holder::start(&mut w, h, at(tr, head_wait));
    assert_eq!(take(), strs(&["perform head_wait", "scheduled tail"]));
    assert_eq!(queue(&w, h), strs(&["tail 2"]));

    let h2 = runtime_holder(&mut w);
    schedule(&mut w, h2, at(tr, head));
    assert_eq!(take(), strs(&["perform head", "scheduled head", "scheduled tail"]));
    assert_eq!(queue(&w, h2), strs(&["tail 2"]));
}

#[test]
fn alongside_the_next_actions_delay_is_the_carried_delay_less_the_rows_plus_its_own() {
    let mut w = world();
    let mut t = ActionTree::default();
    let tail = row(&mut t, "tail", |p| p.row.delay_ms = 100);
    let head = row(&mut t, "head", |p| {
        p.row.delay_ms = 300;
        p.row.next_action = Some(tail);
    });
    let tr = adopt(&mut w, t);
    let h = runtime_holder(&mut w);
    action_holder::schedule_immediate(&mut w, h, at(tr, head), 1000, true);
    assert_eq!(queue(&w, h), strs(&["head 20", "tail 16"]));

    take();
    let h2 = runtime_holder(&mut w);
    action_holder::schedule_immediate(&mut w, h2, at(tr, head), 100, true);
    assert_eq!(queue(&w, h2), strs(&["head 2"]));
    assert_eq!(take(), strs(&["scheduled head", "perform tail", "scheduled tail"]));
}

#[test]
fn a_pending_pass_swaps_the_last_entry_into_the_one_it_takes() {
    let mut w = world();
    let build = |w: &mut BattleWorld, b_phase: i32| {
        let mut t = ActionTree::default();
        let ids: Vec<ActionId> = ["a", "b", "c", "d"]
            .iter()
            .map(|n| {
                row(&mut t, n, |p| {
                    p.row.delay_ms = 50;
                    p.row.phase = if *n == "b" { b_phase } else { 1 };
                })
            })
            .collect();
        let tr = adopt(w, t);
        ids.into_iter().map(|id| at(tr, id)).collect::<Vec<_>>()
    };
    let rows = build(&mut w, 2);
    let h = runtime_holder(&mut w);
    for r in &rows {
        schedule(&mut w, h, *r);
    }
    take();
    end_of_tick(&mut w, h);
    pending_pass(&mut w, h, 1);
    assert_eq!(take(), strs(&["perform a", "perform d", "perform c"]));
    assert_eq!(queue(&w, h), strs(&["b 0"]));

    let rows = build(&mut w, 1);
    let h2 = runtime_holder(&mut w);
    for r in &rows {
        schedule(&mut w, h2, *r);
    }
    take();
    end_of_tick(&mut w, h2);
    pending_pass(&mut w, h2, 1);
    assert_eq!(take(), strs(&["perform a", "perform d", "perform c", "perform b"]));
    assert!(queue(&w, h2).is_empty());
}
