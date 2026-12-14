//! The context a chain of actions shares: the group's three modes, the context with a queue entry
//! and a next action, and the board writes and reads. Left out: the Interval case (another
//! owner's run).

use super::*;
use crate::battle::action::action_context::{self, ContextRef};
use crate::battle::action::action_holder::{end_of_tick, pending_pass, run_pass};
use crate::battle::action::battle_action::probe::{ProbeGate, take, take_contexts};
use crate::battle::action::blackboard_set_int::BlackboardSetInt;
use crate::battle::action::context_to_variable::ContextToVariable;
use crate::battle::action::functions::IntSupplier;
use crate::battle::action::group::{ContextMode, Group};

/// ActionContextTest.Leaf: records its name and the context it starts with.
fn leaf(tree: &mut ActionTree, row: ActionRow) -> ActionId {
    probe(tree, row, |p| p.records_context = true)
}

fn group(tree: &mut ActionTree, name: &str, mode: ContextMode, parts: Vec<ActionId>) -> ActionId {
    group_delayed(tree, name, mode, parts, Vec::new())
}

fn group_delayed(
    tree: &mut ActionTree,
    name: &str,
    mode: ContextMode,
    parts: Vec<ActionId>,
    delays: Vec<i32>,
) -> ActionId {
    tree.push(Action::Group(Group::new(ActionRow::named(name), parts, delays, mode)))
}

fn now(w: &mut BattleWorld, h: EntityRef, action: ActionRef) {
    action_holder::schedule_immediate(w, h, action, 0, true);
}

#[test]
fn a_key_is_its_names_hash() {
    assert_eq!(action_context::key("a"), 0xe40c292c_u32 as i32);
    assert_eq!(action_context::key("victim_hp"), 2024048246);
    let mut context = action_context::ActionContext::default();
    context.write(true, 1, 10);
    assert_eq!(context.read(1), Some(10));
    context.write(false, 1, 20);
    assert_eq!(context.read(1), Some(20));
    assert_eq!(context.read(2), None);
}

#[test]
fn the_modes_decide_the_context_of_the_parts() {
    let mut w = world();
    let mut t = ActionTree::default();
    let a = leaf(&mut t, ActionRow::named("a"));
    let b = leaf(&mut t, ActionRow::named("b"));
    let create = group(&mut t, "create", ContextMode::Create, vec![a, b]);
    let own = leaf(&mut t, ActionRow::named("own"));
    let dropped = leaf(&mut t, ActionRow::named("dropped"));
    let none = group(&mut t, "none", ContextMode::None, vec![dropped]);
    let inherited = leaf(&mut t, ActionRow::named("inherited"));
    let inherit = group(&mut t, "inherit", ContextMode::Inherit, vec![inherited]);
    let outer = group(&mut t, "outer", ContextMode::Create, vec![own, none, inherit]);
    let made = leaf(&mut t, ActionRow::named("made"));
    let alone = group(&mut t, "alone", ContextMode::Inherit, vec![made]);
    let bare = leaf(&mut t, ActionRow::named("bare"));
    let plain = group(&mut t, "plain", ContextMode::None, vec![bare]);
    let tr = adopt(&mut w, t);
    let h = holder(&mut w, Listener::None);

    now(&mut w, h, at(tr, create));
    now(&mut w, h, at(tr, create));
    assert_eq!(take(), strs(&["a", "b", "a", "b"]));
    let c = take_contexts();
    assert!(c[0].is_some());
    assert_eq!(c[0], c[1]);
    assert!(c[2].is_some());
    assert_eq!(c[2], c[3]);
    assert_ne!(c[0], c[2]);

    now(&mut w, h, at(tr, outer));
    assert_eq!(take(), strs(&["own", "dropped", "inherited"]));
    let c = take_contexts();
    assert!(c[0].is_some());
    assert!(c[1].is_none());
    assert_eq!(c[2], c[0]);

    now(&mut w, h, at(tr, alone));
    now(&mut w, h, at(tr, plain));
    assert_eq!(take(), strs(&["made", "bare"]));
    let c = take_contexts();
    assert!(c[0].is_some());
    assert!(c[1].is_none());
}

#[test]
fn the_context_goes_with_the_queue_and_the_next_action() {
    let mut w = world();
    let mut t = ActionTree::default();
    let after = leaf(&mut t, ActionRow::named("after"));
    let alongside = leaf(&mut t, ActionRow::named("alongside"));
    let mut waits_row = ActionRow::named("waits");
    waits_row.next_action = Some(after);
    waits_row.next_action_wait = true;
    let waits = leaf(&mut t, waits_row);
    let mut leads_row = ActionRow::named("leads");
    leads_row.next_action = Some(alongside);
    let leads = leaf(&mut t, leads_row);
    let first = leaf(&mut t, ActionRow::named("now"));
    let g = group_delayed(&mut t, "group", ContextMode::Create, vec![first, waits, leads], vec![0, 100, 100]);
    let tr = adopt(&mut w, t);
    let h = holder(&mut w, Listener::None);
    now(&mut w, h, at(tr, g));
    for tick in 1..=4 {
        pending_pass(&mut w, h, 1);
        run_pass(&mut w, h, tick);
        end_of_tick(&mut w, h);
    }
    let mut names = take();
    names.sort();
    assert_eq!(names, strs(&["after", "alongside", "leads", "now", "waits"]));
    let c: Vec<Option<ContextRef>> = take_contexts();
    assert!(c.iter().all(Option::is_some));
    assert!(c.iter().all(|x| *x == c[0]));
}

#[test]
fn a_board_write_writes_the_context() {
    let mut w = world();
    let h = holder(&mut w, Listener::None);
    let key = action_context::key("PosX");
    let other = action_context::key("PosY");
    let mut t = ActionTree::default();
    let main = t.push(Action::BlackboardSetInt(BlackboardSetInt::new(
        ActionRow::named("main"),
        false,
        key,
        Some(IntSupplier::Probe(ProbeGate::HasContext(h))),
    )));
    let scratch = t.push(Action::BlackboardSetInt(BlackboardSetInt::new(
        ActionRow::named("scratch"),
        true,
        other,
        Some(IntSupplier::Const(3)),
    )));
    let reads = leaf(&mut t, ActionRow::named("reads"));
    let writes = group(&mut t, "writes", ContextMode::Create, vec![main, scratch, reads]);
    let bare = t.push(Action::BlackboardSetInt(BlackboardSetInt::new(
        ActionRow::named("bare"),
        false,
        key,
        Some(IntSupplier::Probe(ProbeGate::Never)),
    )));
    let tr = adopt(&mut w, t);
    now(&mut w, h, at(tr, writes));
    let context = take_contexts()[0].expect("a context");
    let board = w.context(context);
    assert_eq!(board.read_board(false, key), Some(7));
    assert_eq!(board.read_board(true, other), Some(3));
    assert_eq!(board.read_board(false, other), None);
    assert_eq!(board.read(other), Some(3));

    now(&mut w, h, at(tr, bare));
}

#[test]
fn a_copy_into_a_variable_reads_one_board() {
    let mut w = world();
    let h = holder_at(&mut w, Listener::None, true, 0);
    let key = action_context::key("tombstone_hp_percent");
    let mut t = ActionTree::default();
    let write = t.push(Action::BlackboardSetInt(BlackboardSetInt::new(
        ActionRow::named("write"),
        true,
        key,
        Some(IntSupplier::Const(5)),
    )));
    let from_main = t.push(Action::ContextToVariable(ContextToVariable::new(
        ActionRow::named("fromMain"),
        false,
        key,
        9,
        3,
    )));
    let from_scratch = t.push(Action::ContextToVariable(ContextToVariable::new(
        ActionRow::named("fromScratch"),
        true,
        key,
        9,
        4,
    )));
    let copies = group(&mut t, "copies", ContextMode::Create, vec![write, from_main, from_scratch]);
    let bare = t.push(Action::ContextToVariable(ContextToVariable::new(ActionRow::named("bare"), true, key, 9, 6)));
    let tr = adopt(&mut w, t);
    now(&mut w, h, at(tr, copies));
    assert_eq!(w.aoo(h).variables.get(&3), Some(&9));
    assert_eq!(w.aoo(h).variables.get(&4), Some(&5));

    now(&mut w, h, at(tr, bare));
    assert!(!w.aoo(h).variables.contains_key(&6));
}
