
use std::panic::{AssertUnwindSafe, catch_unwind};

use crsim_core::battle::r#match::hand::Hand;

fn dealt() -> Hand {
    let mut hand = Hand::new();
    hand.deal(&[0, 1, 2, 3, 4, 5, 6, 7]);
    hand
}

#[test]
fn a_rearranged_hand_holds_the_same_cards_in_the_given_places() {
    let mut hand = dealt();
    hand.rearrange(&[1, 4, 7], &[7, 1, 4]);
    assert_eq!(hand.slots(), [0, 7, 2, 3]);
    assert_eq!(hand.queue(), [1, 5, 6, 4]);
}

#[test]
fn a_rearrangement_of_other_cards_or_places_is_refused() {
    let mut hand = dealt();
    assert!(catch_unwind(AssertUnwindSafe(|| hand.rearrange(&[0, 1], &[0, 5]))).is_err());
    assert!(catch_unwind(AssertUnwindSafe(|| hand.rearrange(&[8], &[0]))).is_err());
    assert_eq!(hand.slots(), [0, 1, 2, 3]);
}
