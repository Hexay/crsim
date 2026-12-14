//! Clan-war battles: the server replay 20261129-142921 (CW_Battle_1v1, gmt 7, no tower selections)
//! reads as the Ladder battle whose decks hold King_PrincessTowers at the king level less 1, plus
//! its end's roll for each player.

mod replay_support;

use crsim_core::battle::replay::scenario_plan::ScenarioPlan;
use replay_support::*;
use serde_json::{Value, json};

const CW_BATTLE: &str = "references/16.635.8-server/battles/20261129-142921/scenario.json";

fn clan_war() -> Option<Value> {
    recorded_or_skip(CW_BATTLE)
}

/// The same battle as a Ladder replay writes it: Ladder's header, no war fields, and each deck's
/// King_PrincessTowers selection at the king level less 1.
fn as_ladder(mut s: Value) -> Value {
    let battle = at(&mut s, "/battle").as_object_mut().unwrap();
    for field in ["cw", "wmap", "cwl", "cwl2"] {
        battle.remove(field);
    }
    battle.insert("gmt".into(), json!(1));
    battle.insert("trail".into(), json!(170_000_000));
    for side in 0..2 {
        let king = s["battle"]["hbd"][side]["kt"].as_i64().unwrap();
        let selection = json!([{"newu": false, "newf": false, "d": 159_000_000, "l": king - 1, "t": 0, "c": 0}]);
        at(&mut s, &format!("/battle/deck{side}")).as_object_mut().unwrap().insert("sc".into(), selection);
    }
    s
}

#[test]
fn reads_as_the_ladder_battle_with_princess_towers_at_the_king_level_less_one() {
    let Some(s) = clan_war() else { return };
    assert!(survey(&s).is_empty(), "{:?}", survey(&s));
    let cw = translate(&s).expect("plan");
    let ladder = translate(&as_ladder(s)).expect("plan");
    assert!(!ladder.clan_war);
    assert_eq!(cw, ScenarioPlan { clan_war: true, ..ladder });
}

#[test]
fn a_preparation_day_plays_as_a_war_day() {
    let Some(mut s) = clan_war() else { return };
    let war = translate(&s).expect("plan");
    *at(&mut s, "/battle/cw") = json!({"prep": true});
    assert!(survey(&s).is_empty(), "{:?}", survey(&s));
    assert_eq!(translate(&s).expect("plan"), war);
}

#[test]
fn refuses_another_cw_and_the_war_fields_outside_a_clan_war() {
    let Some(original) = clan_war() else { return };
    let mut s = original.clone();
    *at(&mut s, "/battle/cw") = json!({"prep": 1});
    let inputs: Vec<String> = survey(&s).into_iter().map(|r| r.input).collect();
    assert_eq!(inputs, [r#"cw={"prep":1}"#]);
    let mut s = original;
    at(&mut s, "/battle").as_object_mut().unwrap().remove("cw");
    let inputs: Vec<String> = survey(&s).into_iter().map(|r| r.input).collect();
    assert!(inputs.contains(&"battle.wmap".to_owned()), "{inputs:?}");
}
