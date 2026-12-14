//! 2v2 (TvT) replay reading, on the native recordings under references/16.635.8-2v2 in the data
//! root.

mod replay_support;

use crsim_core::battle::replay::scenario_plan::ScenarioPlan;
use replay_support::*;
use serde_json::{Value, json};

const RECORDINGS: [&str; 3] = ["20261128-123411", "20261128-194047", "20261128-194856"];

fn recording(stem: &str) -> Option<Value> {
    recorded_or_skip(&format!("references/16.635.8-2v2/battles/{stem}/scenario.json"))
}

#[test]
fn reads_each_recording_as_four_players_on_the_2v2_towers() {
    for stem in RECORDINGS {
        let Some(scenario) = recording(stem) else { return };
        assert!(survey(&scenario).is_empty(), "{stem}: {:?}", survey(&scenario));
        let plan = translate(&scenario).expect("plan");
        assert_eq!(plan.game_mode, "TeamVsTeam", "{stem}");
        assert_eq!(plan.decks.len(), 4, "{stem}");
        assert_eq!(plan.accounts.len(), 4, "{stem}");
        assert_eq!(plan.excluded_evolutions.len(), 4, "{stem}");
        assert!(plan.towers.iter().all(|t| t.spawn_group == "King_PrincessTowers2v2"), "{stem}");
        let observer = scenario["capture"]["observer_side"].as_i64().expect("an observer team") as i32;
        assert_eq!(plan.hidden_side, 1 - observer, "{stem}: the hidden side is the other team");
        assert_ne!(plan.hidden_side, ScenarioPlan::NONE_HIDDEN);
    }
}

#[test]
fn every_command_names_one_of_the_four_players() {
    let Some(scenario) = recording(RECORDINGS[0]) else { return };
    let plan = translate(&scenario).expect("plan");
    let mut per_side = [0; 4];
    for play in &plan.plays {
        per_side[play.side as usize] += 1;
    }
    assert_eq!(per_side, [13, 12, 13, 2], "cmd counts per avatar");
}

#[test]
fn refuses_two_avatars_of_one_account() {
    let Some(mut scenario) = recording(RECORDINGS[0]) else { return };
    let first = scenario["battle"]["avatar0"].clone();
    *at(&mut scenario, "/battle/avatar2/accountID.hi") = first["accountID.hi"].clone();
    *at(&mut scenario, "/battle/avatar2/accountID.lo") = first["accountID.lo"].clone();
    let found: Vec<String> = survey(&scenario).into_iter().map(|r| r.feature).collect();
    assert!(found.iter().any(|f| f.contains("two sides of one account")), "{found:?}");
}

#[test]
fn refuses_a_2v2_battle_under_a_1v1_row() {
    let Some(mut scenario) = recording(RECORDINGS[0]) else { return };
    *at(&mut scenario, "/battle/gamemode") = json!(72_000_006);
    let found: Vec<String> = survey(&scenario).into_iter().map(|r| r.feature).collect();
    assert!(found.iter().any(|f| f.contains("deck2")), "{found:?}");
}
