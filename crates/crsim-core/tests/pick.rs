//! PickMode battles: natives 20261129-150814 (every pick a command) and 20261130-062601 (four auto-picks)
//! draw the pool and auto-picks on the battle random, fill slot k with a side's k-th pick, start the step after the
//! last pick's pause and re-deal side 0 first.

mod replay_support;

use replay_support::*;
use serde_json::Value;

const ALL_COMMANDS: &str = "20261129-150814";
const FOUR_AUTOS: &str = "20261130-062601";
const POOL_DRAWS: usize = 307;
const AUTO_DRAWS: usize = 35;

fn server(stamp: &str) -> Option<Value> {
    recorded_or_skip(&format!("references/16.635.8-server/battles/{stamp}/scenario.json"))
}

#[test]
fn the_decks_are_the_picks_and_the_battle_starts_after_the_last_pause() {
    for (stamp, ticks, autos) in [(ALL_COMMANDS, 2316, 0), (FOUR_AUTOS, 2234, 4)] {
        let Some(s) = server(stamp) else { return };
        assert!(survey(&s).is_empty(), "{stamp}: {:?}", survey(&s));
        let plan = translate(&s).expect("plan");
        assert_eq!((plan.draft_ticks, plan.draft_deal_order.as_slice()), (ticks, &[0, 1][..]), "{stamp}");
        assert_eq!(plan.draft_draws.len(), POOL_DRAWS + AUTO_DRAWS * autos, "{stamp}");
        for play in &plan.plays {
            let slot = ((play.item as u32 >> 22) & 0x3f) as usize - 1;
            assert_eq!(plan.decks[play.side as usize][slot], play.card, "{stamp} cmd[{}]", play.index);
        }
    }
}

#[test]
fn a_pick_out_of_turn_refuses() {
    let Some(mut s) = server(ALL_COMMANDS) else { return };
    let first = s["cmd"].as_array().unwrap().iter().position(|c| c["ct"] == 172).expect("a pick");
    let other = if s["cmd"][first]["c"]["idLo"] == s["battle"]["avatar0"]["accountID.lo"] { 1 } else { 0 };
    for field in ["idHi", "idLo"] {
        let id = s["battle"][format!("avatar{other}")][format!("accountID.{}", field[2..].to_lowercase())].clone();
        *at(&mut s, &format!("/cmd/{first}/c/{field}")) = id;
    }
    let found: Vec<String> = survey(&s).into_iter().map(|r| r.feature).collect();
    assert!(found.iter().any(|f| f.contains("the pick phase rejects")), "{found:?}");
}

/// With the last pick command gone, its turn opens 19 steps after the one before lands and times out 240 steps
/// later (turn plus grace); the pause after an auto-pick is 20 steps, and the battle starts the step after.
#[test]
fn a_turn_with_no_pick_ends_in_an_auto_pick() {
    let Some(mut s) = server(ALL_COMMANDS) else { return };
    let cmds = s["cmd"].as_array_mut().unwrap();
    let picks: Vec<usize> = (0..cmds.len()).filter(|&i| cmds[i]["ct"] == 172).collect();
    let before = cmds[picks[picks.len() - 2]]["c"]["t2"].as_i64().unwrap();
    cmds.remove(picks[picks.len() - 1]);
    // the auto-pick's card may differ from the one the plays name
    cmds.retain(|c| c["ct"] == 172);
    let plan = translate(&s).expect("plan");
    assert_eq!(i64::from(plan.draft_ticks), before + 19 + 240 + 20 + 1);
    assert_eq!(plan.draft_draws.len(), POOL_DRAWS + AUTO_DRAWS);
}
