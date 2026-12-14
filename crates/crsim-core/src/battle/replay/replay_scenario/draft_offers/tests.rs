use super::*;

fn names(prefix: &str, n: usize) -> Vec<String> {
    (0..n).map(|i| format!("{prefix}{i}")).collect()
}

/// Eight sets of seven cards each, all distinct.
fn sets() -> Sets {
    names("set", 8).into_iter().enumerate().map(|(i, s)| (s, names(&format!("c{i}_"), 7))).collect()
}

#[test]
fn a_competitive_draw_that_fails_retries_with_the_next_seed() {
    let all = names("set", 8);
    let required = all[..7].to_vec();
    // The eighth set is one draw in a thousand: about a third of the attempts exhaust the 999 tries.
    let mut optional = vec![all[0].clone(); 999];
    optional.push(all[7].clone());
    let sets = sets();
    let seed = (1..10_000)
        .find(|&s| competitive_attempt(&sets, &required, &optional, &mut BattleRandom::new(s)).is_none())
        .expect("a failing first attempt");
    let retried = (1..COMPETITIVE_ATTEMPTS)
        .find_map(|a| competitive_attempt(&sets, &required, &optional, &mut BattleRandom::new(seed + a)))
        .expect("a later attempt draws");
    assert_eq!(competitive_offers(&sets, &required, &optional, seed), Some(retried.clone()));
    assert_eq!(retried.len(), ROUNDS * PLAYERS * choices(true));
    assert_eq!(retried.iter().collect::<BTreeSet<_>>().len(), retried.len(), "distinct offers");
}

#[test]
fn a_competitive_row_of_too_few_sets_never_draws() {
    let all = names("set", 8);
    assert_eq!(competitive_offers(&sets(), &all[..3], &all[3..7], 7), None);
}

#[test]
fn a_draft_takes_two_cards_a_set_and_leaves_a_taken_card_out_of_the_pool() {
    let sets = sets();
    let all = names("set", 8);
    let mut pool: BTreeSet<String> = sets.values().flatten().cloned().collect();
    let offers = draft_offers(&sets, &all[..5], &all[5..], &mut pool, &mut BattleRandom::new(42)).expect("16 cards");
    assert_eq!(offers.len(), DRAFT_CARDS);
    for pair in offers.chunks(2) {
        assert_eq!(pair[0][..pair[0].find('_').unwrap()], pair[1][..pair[1].find('_').unwrap()], "a pair is one set's");
    }
    assert!(offers.iter().all(|c| !pool.contains(c)));
    assert_eq!(pool.len(), 8 * 7 - DRAFT_CARDS);
}

#[test]
fn a_draft_whose_sets_leave_fewer_than_sixteen_cards_refuses() {
    let sets = sets();
    let all = names("set", 8);
    let mut pool: BTreeSet<String> = sets.values().flatten().cloned().collect();
    assert_eq!(draft_offers(&sets, &all[..3], &all[3..6], &mut pool, &mut BattleRandom::new(1)), None);
}

#[test]
fn a_draft_draws_from_its_events_deck_else_its_selections_row() {
    assert_eq!(deck_row(Some("Draft_v1"), false, true), "Draft_v1");
    assert_eq!(deck_row(None, false, false), DRAFT_ROW);
    assert_eq!(deck_row(None, false, true), TOUCHDOWN_ROW);
    assert_eq!(deck_row(None, true, false), COMPETITIVE_ROW);
}

#[test]
fn an_offer_reads_its_side_round_and_choice() {
    let offers = names("o", 48);
    assert_eq!(offer(&offers, true, 1, 2, 2), "o17");
    assert_eq!(offer(&offers[..16], false, 1, 3, 1), "o15");
}
