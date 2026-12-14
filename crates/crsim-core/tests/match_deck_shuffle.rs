
mod match_support;

use crsim_core::battle::r#match::deck_shuffle::DeckShuffle;
use match_support::{card, eight_plain};

#[test]
fn the_reference_orders() {
    assert_eq!(DeckShuffle::order(&eight_plain(), 270369), [5, 2, 1, 7, 6, 3, 0, 4]);
    assert_eq!(DeckShuffle::order(&eight_plain(), 67601921), [0, 4, 1, 3, 7, 2, 6, 5]);
}

#[test]
fn an_omitted_card_is_never_opened() {
    let mut deck = eight_plain();
    deck[2] = card("Mirror", 1, false, true, true);
    deck[6] = card("ElixirCollector", 6, false, true, false);
    for seed in 0..500 {
        let order = DeckShuffle::order(&deck, seed * 7919);
        assert!(!order[..4].contains(&2) && !order[..4].contains(&6), "seed {seed}: {order:?}");
        let mut sorted = order.clone();
        sorted.sort();
        assert_eq!(sorted, [0, 1, 2, 3, 4, 5, 6, 7]);
    }
}

// Native 20261130-022554: MirrorDeck_Friendly with Mirror at slot 0.
#[test]
fn an_in_order_deal_moves_a_held_card_last() {
    let mut deck = eight_plain();
    assert_eq!(DeckShuffle::in_order(&deck), [0, 1, 2, 3, 4, 5, 6, 7]);
    deck[0] = card("Mirror", 1, false, true, true);
    assert_eq!(DeckShuffle::in_order(&deck), [1, 2, 3, 4, 5, 6, 7, 0]);
}

#[test]
fn a_forced_card_is_first() {
    let mut deck = eight_plain();
    deck[5] = card("Forced", 3, true, false, false);
    assert_eq!(DeckShuffle::order(&deck, 12345)[0], 5);
}
