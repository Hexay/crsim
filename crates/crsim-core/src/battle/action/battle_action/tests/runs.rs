//! ActionRuntimeTest's run cases: instances and their removal, the forced stop, the singleton
//! re-trigger and the row's tags on a run.

use super::*;
use crate::battle::action::action_holder::run_pass;
use crate::battle::action::battle_action::probe::{HEARD, take, take_events};
use crate::battle::action::functions::IntSupplier;

#[test]
fn an_instance_is_stepped_once_per_run_pass_and_removed_at_the_pass_after_it_finishes() {
    let mut w = world();
    let mut t = ActionTree::default();
    let lasting = row(&mut t, "lasting", |p| p.lasting = true);
    let tr = adopt(&mut w, t);
    let h = runtime_holder(&mut w);
    action_holder::start(&mut w, h, at(tr, lasting));
    assert_eq!(take(), strs(&["perform lasting", "new instance lasting"]));
    assert_eq!(running(&w, h), strs(&["lasting"]));
    run_pass(&mut w, h, 1);
    assert_eq!(take(), strs(&["update lasting"]));
    run_pass(&mut w, h, 2);
    assert_eq!(take(), strs(&["update lasting"]));
    assert_eq!(action_holder::holder(&w, h).expect("a holder").last_tick, 2);

    probe::finish_on_next_update("lasting");
    run_pass(&mut w, h, 3);
    assert_eq!(take(), strs(&["update lasting"]));
    assert_eq!(running(&w, h), strs(&["lasting"]), "still listed after finishing");
    run_pass(&mut w, h, 4);
    assert_eq!(take(), strs(&["owner sees instance end lasting"]));
    assert!(running(&w, h).is_empty());
}

#[test]
fn a_forced_stop_is_checked_before_the_update_and_removes_the_run_in_the_same_pass() {
    let mut w = world();
    let mut t = ActionTree::default();
    let stopping = row(&mut t, "stopping", |p| {
        p.lasting = true;
        p.row.force_stop_if = Some(IntSupplier::Const(1));
    });
    let keeping = row(&mut t, "keeping", |p| {
        p.lasting = true;
        p.row.force_stop_if = Some(IntSupplier::Const(0));
    });
    let tr = adopt(&mut w, t);
    let h = runtime_holder(&mut w);
    action_holder::start(&mut w, h, at(tr, keeping));
    action_holder::start(&mut w, h, at(tr, stopping));
    take();
    run_pass(&mut w, h, 1);
    assert_eq!(
        take(),
        strs(&["update keeping", "force stop stopping", "owner sees instance end stopping"])
    );
    assert_eq!(running(&w, h), strs(&["keeping"]));
}

#[test]
fn a_singleton_retriggers_its_live_run_instead_of_starting_a_second() {
    let mut w = world();
    let mut t = ActionTree::default();
    let once = row(&mut t, "once", |p| {
        p.lasting = true;
        p.row.singleton = true;
    });
    let many = row(&mut t, "many", |p| p.lasting = true);
    let tr = adopt(&mut w, t);
    let h = runtime_holder(&mut w);
    action_holder::start(&mut w, h, at(tr, once));
    take();
    action_holder::start(&mut w, h, at(tr, once));
    assert_eq!(take(), strs(&["retrigger once"]));
    assert_eq!(running(&w, h), strs(&["once"]));

    let h2 = runtime_holder(&mut w);
    action_holder::start(&mut w, h2, at(tr, many));
    action_holder::start(&mut w, h2, at(tr, many));
    assert_eq!(running(&w, h2), strs(&["many", "many"]));
}

#[test]
fn a_finished_singleton_starts_a_new_run_the_listener_hears_a_retrigger_before_it() {
    let mut w = world();
    let mut t = ActionTree::default();
    let once = row(&mut t, "once", |p| {
        p.lasting = true;
        p.row.singleton = true;
    });
    let tr = adopt(&mut w, t);
    let h = holder(&mut w, Listener::Probe(HEARD));
    probe::finish_on_next_update("once");
    action_holder::start(&mut w, h, at(tr, once));
    action_holder::start(&mut w, h, at(tr, once));
    run_pass(&mut w, h, 1);
    take();
    action_holder::start(&mut w, h, at(tr, once));
    assert_eq!(take(), strs(&["perform once", "new instance once"]));
    assert_eq!(running(&w, h), strs(&["once", "once"]));
    assert_eq!(take_events(), strs(&["starting once", "retriggering once", "starting once"]));
}

#[test]
fn a_singleton_row_built_twice_retriggers_the_others_run() {
    let mut w = world();
    let make = |w: &mut BattleWorld| {
        let mut t = ActionTree::default();
        let id = row(&mut t, "once", |p| {
            p.lasting = true;
            p.row.singleton = true;
        });
        at(adopt(w, t), id)
    };
    let first = make(&mut w);
    let second = make(&mut w);
    let h = runtime_holder(&mut w);
    action_holder::start(&mut w, h, first);
    take();
    action_holder::start(&mut w, h, second);
    assert_eq!(take(), strs(&["retrigger once"]));
    assert_eq!(running(&w, h), strs(&["once"]));
}

#[test]
fn a_run_carries_its_rows_tags() {
    let mut w = world();
    let mut t = ActionTree::default();
    let tagged = row(&mut t, "tagged", |p| {
        p.lasting = true;
        p.row.tags = 0x1234;
    });
    let tr = adopt(&mut w, t);
    let h = runtime_holder(&mut w);
    action_holder::start(&mut w, h, at(tr, tagged));
    let run = &action_holder::holder(&w, h).expect("a holder").running[0];
    assert_eq!(run.tags, 0x1234);
    assert_eq!(run.action, at(tr, tagged));
}
