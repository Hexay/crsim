
use crsim_core::battle::target_locks::TargetLocks;

const CHANNEL: i32 = 1;
const A: i32 = 10;
const B: i32 = 11;
const T98: i32 = 98;
const T99: i32 = 99;

#[test]
fn the_post_pass_grants_the_highest_priority() {
    let mut locks = TargetLocks::new();
    assert!(locks.request(A, T99, CHANNEL, 5, 0));
    assert!(locks.request(B, T99, CHANNEL, 7, 0));
    assert!(!locks.claim(B, T99, CHANNEL), "nothing held before the post-pass");
    locks.post_pass();
    assert!(locks.claim(B, T99, CHANNEL));
    assert!(!locks.claim(A, T99, CHANNEL));
    assert!(locks.held_by_other(A, T99, CHANNEL));
    assert!(!locks.held_by_other(A, T99, 0), "another channel");
}

#[test]
fn the_first_of_equals_keeps_it() {
    let mut locks = TargetLocks::new();
    locks.request(A, T99, CHANNEL, 5, 0);
    locks.request(B, T99, CHANNEL, 5, 0);
    locks.post_pass();
    assert!(locks.claim(A, T99, CHANNEL));
    assert!(!locks.claim(B, T99, CHANNEL));
}

#[test]
fn a_locked_target_answers_only_its_holder() {
    let mut locks = TargetLocks::new();
    locks.request(A, T99, CHANNEL, 5, 0);
    locks.post_pass();
    assert!(locks.request(A, T99, CHANNEL, 5, 2));
    assert!(!locks.request(A, T99, CHANNEL, 5, 0), "without the flag");
    assert!(!locks.request(B, T99, CHANNEL, 9, 2), "another asker");
}

#[test]
fn a_release_waits_for_the_pre_pass() {
    let mut locks = TargetLocks::new();
    locks.request(A, T99, CHANNEL, 5, 0);
    locks.post_pass();
    locks.release(B, T99, CHANNEL);
    locks.release(A, T99, CHANNEL);
    assert!(locks.claim(A, T99, CHANNEL), "until the pre-pass");
    locks.pre_pass(|_| true);
    assert!(!locks.claim(A, T99, CHANNEL));
}

#[test]
fn the_pre_pass_drops_the_dead() {
    let mut locks = TargetLocks::new();
    locks.request(A, T98, CHANNEL, 5, 0);
    locks.request(A, T99, CHANNEL, 5, 0);
    locks.post_pass();
    locks.pre_pass(|id| id != T99);
    assert!(locks.claim(A, T98, CHANNEL));
    assert!(!locks.claim(A, T99, CHANNEL));
}
