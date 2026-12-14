//! ActionContextTest's Interval case (the rest: battle_action/tests/context.rs).

use crate::battle::action::action_context;
use crate::battle::action::action_holder::{self, Listener, end_of_tick, pending_pass, run_pass};
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::battle_action::probe::{Probe, ProbeGate, take, take_contexts};
use crate::battle::action::battle_action::{Action, ActionTree};
use crate::battle::action::blackboard_set_int::BlackboardSetInt;
use crate::battle::action::functions::{IntSupplier, LongSupplier};
use crate::battle::action::group::{ContextMode, Group};
use crate::battle::action::interval::Interval;
use crate::battle::action::wait_to_activate::tests::{adopt, holder, world};

#[test]
fn an_interval_hands_its_context_on_and_is_stopped_by_it() {
    let mut w = world();
    let key = action_context::key("AlreadyFarted");
    let h = holder(&mut w, Listener::None);
    let mut t = ActionTree::default();
    let writer = t.push(Action::BlackboardSetInt(BlackboardSetInt::new(
        ActionRow::named("farted"),
        false,
        key,
        Some(IntSupplier::Const(1)),
    )));
    let mut seen = Probe::new(ActionRow::named("seen"));
    seen.records_context = true;
    let seen = t.push(Action::Probe(seen));
    let fire = t.push(Action::Group(Group::new(
        ActionRow::named("fire"),
        vec![seen, writer],
        Vec::new(),
        ContextMode::Inherit,
    )));
    let mut check_row = ActionRow::builder("check");
    check_row.force_stop_if = Some(IntSupplier::Probe(ProbeGate::ContextReads(h, key)));
    let check = t.push(Action::Interval(Interval::unlimited(
        check_row,
        100,
        50,
        Some(fire),
        0,
        Some(LongSupplier::Zero),
        Some(IntSupplier::Const(100)),
    )));
    let mut first = Probe::new(ActionRow::named("first"));
    first.records_context = true;
    let first = t.push(Action::Probe(first));
    let egg = t.push(Action::Group(Group::new(
        ActionRow::named("egg"),
        vec![first, check],
        Vec::new(),
        ContextMode::Create,
    )));
    let tr = adopt(&mut w, t);
    action_holder::schedule_immediate(&mut w, h, ActionRef::new(tr, egg), 0, true);

    let mut names = Vec::new();
    let mut fired = Vec::new();
    for tick in 1..=6 {
        pending_pass(&mut w, h, 1);
        let started = take();
        if started.iter().any(|n| n == "seen") {
            fired.push(action_holder::holder(&w, h).expect("a holder").last_tick);
        }
        names.extend(started);
        run_pass(&mut w, h, tick);
        end_of_tick(&mut w, h);
    }

    assert_eq!(names, ["first", "seen"]);
    let contexts = take_contexts();
    assert!(contexts[0].is_some());
    assert_eq!(contexts[1], contexts[0]);
    assert_eq!(fired, [1], "the ticks the interval's action started on");
    assert!(action_holder::holder(&w, h).expect("a holder").running.is_empty());
}
