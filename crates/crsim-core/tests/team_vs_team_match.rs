//! 2v2 (TvT) slice A: per-player elixir, crowns/decided/end by team, the team-wide fallen-king
//! circle with R2's partner princess, R1's payouts, R3's tiebreaker and the R4 cooldown, each against its 1v1 equivalent.

mod team_vs_team_support;

use crsim_core::battle::r#match::ladder_match::{self, LadderMatch};
use team_vs_team_support::{World, ladder, no_tables, refusal, troop};

#[test]
fn each_of_four_players_earns_its_own_elixir() {
    if no_tables() {
        return;
    }
    let mut m = ladder(4, "TeamVsTeam").expect("TvT match");
    assert!(m.is_team_vs_team());
    assert_eq!((m.players_of(0), m.players_of(1)), (vec![0, 2], vec![1, 3]));
    for side in 0..4 {
        assert_eq!(m.side(side).elixir, 60000);
    }
    for _ in 0..10 {
        m.king_visit(2);
    }
    m.side_mut(3).spend(30000);
    assert_eq!([0, 1, 2, 3].map(|s| m.side(s).elixir), [60000, 60000, 61250, 30000]);
    for _ in 0..400 {
        m.king_visit(2);
    }
    assert_eq!(m.side(2).elixir, 100000);

    let mut one = ladder(2, "Ladder").expect("1v1 match");
    assert!(!one.is_team_vs_team());
    one.king_visit(1);
    assert_eq!((one.side(0).elixir, one.side(1).elixir), (60000, 60000 + 178));
}

#[test]
fn crowns_and_the_end_are_keyed_by_team() {
    if no_tables() {
        return;
    }
    let mut w = World::teams();
    assert_eq!((LadderMatch::crowns(&mut w, 0), LadderMatch::crowns(&mut w, 1)), (0, 0));
    w.find(5000003).listed = false;
    assert_eq!(LadderMatch::crowns(&mut w, 0), 1);
    w.find(5000007).listed = false;
    assert_eq!(LadderMatch::crowns(&mut w, 0), 2);
    w.find(5000006).hp = Some(0);
    assert!(!LadderMatch::decided(&mut w), "the partner king does not hold the pool");
    assert_eq!(LadderMatch::crowns(&mut w, 0), 2);
    w.find(5000002).hp = Some(0);
    assert!(LadderMatch::decided(&mut w));
    assert_eq!((LadderMatch::crowns(&mut w, 0), LadderMatch::crowns(&mut w, 1)), (3, 0));
    LadderMatch::after_tick(&mut w, true);
    assert!(w.ladder.is_ended());
    assert_eq!((w.ladder.winner(), w.ladder.end_timer_ms()), (0, 1));
}

#[test]
fn the_fallen_circle_takes_the_team_around_the_primary_and_passes_the_kings_and_the_middle() {
    if no_tables() {
        return;
    }
    let mut w = World::teams();
    w.find(5000007).listed = false;
    w.ents.push(troop(5000100, 1, 11000, 28500));
    w.ents.push(troop(5000101, 3, 7000, 20000));
    w.ents.push(troop(5000102, 0, 11000, 28500));
    w.find(5000002).hp = Some(0);
    for tick in 1..=80 {
        assert_eq!(refusal(|| LadderMatch::update(&mut w, tick)), None);
    }
    assert_eq!(w.circled, vec![5000100, 5000003, 5000101]);
    assert_eq!(w.find(5000006).hp, Some(5789), "the partner king is the pool's, not the circle's");
}

#[test]
fn r2_the_circle_takes_a_partner_princess_tower_at_its_own_growth() {
    if no_tables() {
        return;
    }
    let mut w = World::teams();
    w.find(5000002).hp = Some(0);
    for tick in 1..=10 {
        assert_eq!(refusal(|| LadderMatch::update(&mut w, tick)), None);
    }
    assert_eq!(w.circled, vec![5000003], "8276 off is outside 8000 at tick 10");
    assert_eq!(refusal(|| LadderMatch::update(&mut w, 11)), None);
    assert_eq!(w.circled, vec![5000003, 5000007]);

    let mut one = World::one_v_one();
    one.ents.push(troop(5000100, 1, 9000, 28500));
    one.find(5000003).hp = Some(0);
    assert_eq!(refusal(|| LadderMatch::update(&mut one, 1)), None);
    assert_eq!(one.circled, vec![5000100]);
}

#[test]
fn r3_the_tiebreaker_arms_at_equal_team_crowns() {
    if no_tables() {
        return;
    }
    let mut w = World::teams();
    w.find(5000000).hp = Some(0);
    w.find(5000002).hp = Some(0);
    assert_eq!(refusal(|| LadderMatch::before_commands(&mut w)), None);
    assert!(!w.ladder.is_ended(), "the TvT tiebreaker is armed");

    let mut one = World::one_v_one();
    one.find(5000000).hp = Some(0);
    one.find(5000003).hp = Some(0);
    assert_eq!(refusal(|| LadderMatch::before_commands(&mut one)), None);
    assert!(!one.ladder.is_ended(), "the 1v1 tiebreaker is armed");
}

#[test]
fn r4_a_2v2_play_waits_for_the_2v2_start_cooldown() {
    if no_tables() {
        return;
    }
    let mut w = World::teams();
    assert_eq!(w.ladder.start_cooldown_ticks, 140);
    let index = w.hand_card(2);
    assert_eq!(LadderMatch::gate(&mut w, 2, index, 3, 50), ladder_match::START_COOLDOWN);
    assert_eq!(LadderMatch::gate(&mut w, 2, index, 3, 139), ladder_match::START_COOLDOWN);
    assert_eq!(LadderMatch::gate(&mut w, 2, index, 3, 140), 0);
    assert_eq!(LadderMatch::gate(&mut w, 2, index, 3, 204), 0);

    let mut one = World::one_v_one();
    let index = one.hand_card(1);
    assert_eq!(LadderMatch::gate(&mut one, 1, index, 3, 100), 0);
}

#[test]
fn a_dead_pool_gates_both_players_of_its_team() {
    if no_tables() {
        return;
    }
    let mut w = World::teams();
    let index = w.hand_card(3);
    w.find(5000006).hp = Some(0);
    assert_eq!(LadderMatch::gate(&mut w, 3, index, 3, 204), 0);
    w.find(5000002).hp = Some(0);
    assert_eq!(LadderMatch::gate(&mut w, 3, index, 3, 204), ladder_match::OVER);
}

#[test]
fn r1_a_payout_reaches_each_player_alone() {
    if no_tables() {
        return;
    }
    let m = ladder(4, "TeamVsTeam").expect("TvT match");
    assert!(!m.pays(-1) && !m.pays(4) && !m.pays(100));
    for side in 0..4 {
        assert_eq!(refusal(|| m.pays(side)), None, "side {side}");
    }

    let one = ladder(2, "Ladder").expect("1v1 match");
    assert!(one.pays(0) && one.pays(1) && !one.pays(2));
}
