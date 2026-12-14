//! Draft battles: the server replays 20261129-144506 (DraftMode) and 20261129-151825
//! (Draft_Competitive) read their decks from the plays, end the draft 2 ticks after the last pick,
//! deal first from the replay's own decks and re-deal the sides in the order their drafts completed.

mod replay_support;

use crsim_core::battle::replay::replay_scenario::GAME_MODES;
use replay_support::*;
use serde_json::{Value, json};

const DRAFT_MODE: &str = "20261129-144506";
const DRAFT_COMPETITIVE: &str = "20261129-151825";
const PICK: i64 = 89;

fn server(stamp: &str) -> Option<Value> {
    recorded_or_skip(&format!("references/16.635.8-server/battles/{stamp}/scenario.json"))
}

fn side_of(s: &Value, body: &Value) -> usize {
    (0..2).find(|side| s["battle"][format!("avatar{side}")]["accountID.lo"] == body["idLo"]).expect("a side")
}

/// The cmd index of a side's pick `idx`.
fn pick_at(s: &Value, side: usize, idx: i64) -> usize {
    let cmds = s["cmd"].as_array().unwrap();
    (0..cmds.len())
        .find(|&i| cmds[i]["ct"] == PICK && cmds[i]["c"]["idx"] == idx && side_of(s, &cmds[i]["c"]) == side)
        .expect("the pick")
}

#[test]
fn the_decks_are_the_cards_the_plays_name_and_the_draft_ends_after_the_last_pick() {
    for (stamp, ticks, order) in [(DRAFT_MODE, 318, [0, 1]), (DRAFT_COMPETITIVE, 668, [1, 0])] {
        let Some(s) = server(stamp) else { return };
        assert!(survey(&s).is_empty(), "{stamp}: {:?}", survey(&s));
        let plan = translate(&s).expect("plan");
        assert_eq!((plan.draft_ticks, plan.draft_deal_order.as_slice()), (ticks, &order[..]), "{stamp}");
        let own: Vec<usize> = (0..2).map(|side| s["battle"][format!("deck{side}")]["sp"].as_array().unwrap().len()).collect();
        assert_eq!(plan.own_decks.iter().map(Vec::len).collect::<Vec<_>>(), own, "{stamp}");
        for play in &plan.plays {
            let slot = ((play.item as u32 >> 22) & 0x3f) as usize - 1;
            assert_eq!(plan.decks[play.side as usize][slot], play.card, "{stamp} cmd[{}]", play.index);
        }
    }
}

#[test]
fn the_side_whose_draft_completed_first_is_re_dealt_first() {
    let Some(mut s) = server(DRAFT_MODE) else { return };
    let last = pick_at(&s, 1, 3);
    let t2 = s["cmd"][pick_at(&s, 0, 3)]["c"]["t2"].as_i64().unwrap() - 4;
    *at(&mut s, &format!("/cmd/{last}/c/t2")) = json!(t2);
    *at(&mut s, &format!("/cmd/{last}/c/t")) = json!(t2 - 20);
    let plan = translate(&s).expect("plan");
    assert_eq!(plan.draft_deal_order, [1, 0]);
    assert_eq!(i64::from(plan.draft_ticks), t2 + 4 + 2);
}

/// DraftMode's deadline: 30 s of draft time plus DRAFT_PICK_GRACE_MS, in ticks.
const DRAFT_DEADLINE: i32 = 640;

#[test]
fn a_missed_pick_is_given_at_the_deadline_and_its_side_is_re_dealt_last() {
    let Some(mut s) = server(DRAFT_MODE) else { return };
    let missed = pick_at(&s, 0, 3);
    s["cmd"].as_array_mut().unwrap().remove(missed);
    let plan = translate(&s).expect("plan");
    assert_eq!((plan.draft_ticks, plan.draft_deal_order.as_slice()), (DRAFT_DEADLINE + 20 + 2, &[1, 0][..]));
}

#[test]
fn refuses_a_side_whose_picks_skip_one() {
    let Some(mut s) = server(DRAFT_MODE) else { return };
    let skipped = pick_at(&s, 0, 1);
    s["cmd"].as_array_mut().unwrap().remove(skipped);
    let features: Vec<String> = survey(&s).into_iter().map(|r| r.feature).collect();
    assert!(features.iter().any(|f| f.contains("not its first ones")), "{features:?}");
}

/// Native 20261130-030807: side 1 drafted an Elixir Collector it never plays; the offers place it at slot 3.
#[test]
fn the_drafted_decks_are_the_offers_the_picks_choose_unplayed_slots_included() {
    let Some(s) = server("20261130-030807") else { return };
    let plan = translate(&s).expect("plan");
    assert_eq!(
        plan.decks[1],
        ["Musketeer", "Freeze", "HogRider", "Elixir Collector", "Tesla", "FireSpirits", "Firecracker", "Snowball"]
    );
}

#[test]
fn refuses_a_play_of_a_card_its_drafted_slot_does_not_hold() {
    let Some(mut s) = server(DRAFT_COMPETITIVE) else { return };
    let pick = pick_at(&s, 0, 0);
    let choice = s["cmd"][pick]["c"]["choice"].as_i64().unwrap();
    *at(&mut s, &format!("/cmd/{pick}/c/choice")) = json!((choice + 1) % 3);
    let features: Vec<String> = survey(&s).into_iter().map(|r| r.feature).collect();
    assert!(features.iter().any(|f| f.contains("drafted slot does not hold")), "{features:?}");
}

/// Native 20261130-061940: a Draft_Competitive own deck of one card and seven empty slots.
#[test]
fn an_own_deck_may_hold_empty_slots_the_first_deal_skips() {
    let Some(mut s) = server(DRAFT_COMPETITIVE) else { return };
    for slot in 1..8 {
        *at(&mut s, &format!("/battle/deck1/sp/{slot}")) = json!({});
    }
    assert!(survey(&s).is_empty(), "{:?}", survey(&s));
    assert_eq!(translate(&s).expect("plan").own_decks[1].len(), 1);
    s["cmd"].as_array_mut().unwrap().retain(|c| c["ct"] != PICK);
    s["battle"].as_object_mut().unwrap().remove("event");
    let features: Vec<String> = survey(&s).into_iter().map(|r| r.feature).collect();
    assert!(features.iter().any(|f| f.contains("own deck has empty slots")), "{features:?}");
}

/// Natives 154248, 155217: with no pick commands, an event naming a DraftDeck still drafts, every pick missed.
#[test]
fn a_no_pick_replay_whose_event_names_a_draft_deck_drafts_choice_zero() {
    let Some(mut s) = server(DRAFT_COMPETITIVE) else { return };
    s["cmd"] = json!([]);
    let plan = translate(&s).expect("plan");
    s["battle"].as_object_mut().unwrap().remove("event");
    assert_ne!(plan.decks, translate(&s).expect("plan").decks);
}

/// Native 20261130-062114: a Draft_Competitive battle in a player-made tournament (gmt 2).
#[test]
fn a_tournament_battle_carries_its_tournament_id() {
    let Some(mut s) = server(DRAFT_COMPETITIVE) else { return };
    s["battle"].as_object_mut().unwrap().remove("event");
    for (field, value) in [("gmt", 2), ("tps", 1), ("trail", -1), ("te", -1)] {
        s["battle"][field] = json!(value);
    }
    s["battle"]["gr_id_hi"] = json!(1);
    s["battle"]["gr_id_lo"] = json!(2);
    assert!(survey(&s).is_empty(), "{:?}", survey(&s));
}

/// DraftModeInsane is DraftMode on the DoubleElixir timeline, a plain one: the draft is the same.
#[test]
fn a_draft_on_a_plain_timeline_is_played() {
    let Some(mut s) = server(DRAFT_MODE) else { return };
    let insane = tables().table(GAME_MODES).unwrap().row("DraftModeInsane").unwrap().index();
    *at(&mut s, "/battle/gamemode") = json!(72_000_000 + insane);
    assert!(survey(&s).is_empty(), "{:?}", survey(&s));
}
