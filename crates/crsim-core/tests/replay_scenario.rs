//! ReplayScenario against the recorded plans (every corpus scenario's plan byte-equal to
//! scenario_plans.jsonl), and its refusals and NPC battles on corpus replays.

mod replay_support;

use std::io::BufRead;

use crsim_core::battle::replay::npc_deck::NPC_TOWERS;
use crsim_core::battle::replay::replay_format;
use crsim_core::battle::replay::replay_scenario::ReplayScenario;
use crsim_core::battle::replay::scenario_shape::ScenarioShape;
use crsim_core::battle::replay::scenario_error::ScenarioError;
use crsim_core::battle::unit::standard1v1_battle::Towers;
use crsim_tables::JNode;
use replay_support::*;
use serde_json::{Value, json};

#[test]
fn every_corpus_plan_equals_the_recorded_one() {
    if no_tables_or_corpus() || missing(&fixture_path()) {
        return;
    }
    let file = std::fs::File::open(fixture_path()).expect("scenario_plans.jsonl");
    let mut checked = 0;
    let mut differing = Vec::new();
    for line in std::io::BufReader::new(file).lines() {
        let line = line.expect("line");
        let expected: Value = serde_json::from_str(&line).expect("json line");
        let case = expected["case"].as_str().expect("case").to_owned();
        let mut got = json!({"case": case});
        match translate(&scenario(&case)) {
            Ok(plan) => got["plan"] = plan_json(&plan),
            Err(e) => got["error"] = json!(format!("{}: {}", e.error_class(), e.message())),
        }
        if serde_json::to_string(&sorted(got)).expect("json") != line {
            differing.push(case);
        }
        checked += 1;
    }
    assert_eq!(checked, 175, "the corpus's 75 refs and 100 gen cases");
    assert!(differing.is_empty(), "plans differ from the recorded ones: {differing:?}");
}

fn unsupported(scenario: &Value) -> String {
    match refused(scenario) {
        ScenarioError::Unsupported(e) => e.message(),
        other => panic!("expected UnsupportedScenario, got {other}"),
    }
}

#[test]
fn a_corpus_replay_surveys_with_no_refusal() {
    if no_tables_or_corpus() {
        return;
    }
    assert!(survey(&scenario(LADDER)).is_empty());
    assert!(survey(&scenario(TRAINING)).is_empty());
}

#[test]
fn refuses_a_deck_card_without_its_card() {
    if no_tables_or_corpus() {
        return;
    }
    let mut s = scenario(LADDER);
    at(&mut s, "/battle/deck0/sp/1").as_object_mut().unwrap().remove("d");
    match refused(&s) {
        ScenarioError::Failure(f) => {
            assert_eq!(f.error_class(), "IllegalArgument");
            assert!(f.message().contains("the scenario has no d"));
        }
        other => panic!("{other}"),
    }
}

#[test]
fn refuses_slot_flags_other_than_the_evolution_and_hero_slots() {
    if no_tables_or_corpus() {
        return;
    }
    let mut s = scenario(LADDER);
    *at(&mut s, "/battle/deck1/sp/2/el") = json!(4);
    assert!(unsupported(&s).contains("battle.deck1.sp[2].el=4"));
}

#[test]
fn refuses_a_command_of_another_type() {
    if no_tables_or_corpus() {
        return;
    }
    let mut s = scenario(LADDER);
    *at(&mut s, "/cmd/0/ct") = json!(124);
    assert!(unsupported(&s).contains("the command type 124"));
}

#[test]
fn refuses_a_command_run_at_another_delay_than_the_games() {
    if no_tables_or_corpus() {
        return;
    }
    for run in [21, 19] {
        let mut s = scenario(LADDER);
        let given = at(&mut s, "/cmd/0/c/t").as_i64().unwrap();
        *at(&mut s, "/cmd/0/c/t2") = json!(given + run);
        assert_eq!(
            unsupported(&s),
            format!(
                "a command run {run} ticks after it was given, where the game runs every command \
                 20 ticks after, which no battle of the game holds: cmd[0].c.t={given}, \
                 cmd[0].c.t2={}",
                given + run
            )
        );
    }
}

#[test]
fn refuses_a_command_given_before_tick_1_and_reads_one_given_on_tick_1() {
    if no_tables_or_corpus() {
        return;
    }
    let mut s = scenario(LADDER);
    *at(&mut s, "/cmd/0/c/t") = json!(0);
    *at(&mut s, "/cmd/0/c/t2") = json!(20);
    assert_eq!(
        unsupported(&s),
        "a command given before tick 1, which a player's client never stamps: cmd[0].c.t=0"
    );
    *at(&mut s, "/cmd/0/c/t") = json!(1);
    *at(&mut s, "/cmd/0/c/t2") = json!(21);
    let plan = translate(&s).expect("plan");
    assert_eq!((plan.plays[0].given_tick, plan.plays[0].run_tick), (1, 21));
}

#[test]
fn names_the_side_of_an_ability_command_by_its_account() {
    if no_tables_or_corpus() {
        return;
    }
    let mut s = scenario(LADDER);
    let ability = translate(&s).unwrap().abilities[0].index;
    let lo = at(&mut s, "/battle/avatar1/accountID.lo").clone();
    let hi = at(&mut s, "/battle/avatar1/accountID.hi").clone();
    *at(&mut s, &format!("/cmd/{ability}/c/idLo")) = lo;
    *at(&mut s, &format!("/cmd/{ability}/c/idHi")) = hi;
    assert_eq!(translate(&s).unwrap().abilities[0].side, 1);
    let body = at(&mut s, &format!("/cmd/{ability}/c")).as_object_mut().unwrap();
    body.insert("px".into(), json!(3500));
    assert!(unsupported(&s).contains(&format!("cmd[{ability}].c.px")));
}

#[test]
fn refuses_a_tower_selection_or_level_the_simulator_does_not_build() {
    if no_tables_or_corpus() {
        return;
    }
    let mut s = scenario(LADDER);
    *at(&mut s, "/battle/deck1/sc/0/d") = json!(159000003);
    let message = unsupported(&s);
    assert!(message.contains("battle.deck1.sc[0].d=159000003"));
    assert!(!message.contains("hold no table"));
    for level in [-1, 99] {
        let mut s = scenario(LADDER);
        *at(&mut s, "/battle/deck1/sc/0/l") = json!(level);
        assert!(unsupported(&s).contains(&format!("battle.deck1.sc[0].l={level}")));
    }
}

#[test]
fn refuses_another_value_of_a_pinned_field_and_a_field_with_no_mapping() {
    if no_tables_or_corpus() {
        return;
    }
    let mut s = scenario(LADDER);
    *at(&mut s, "/battle/hm") = json!(true);
    assert!(unsupported(&s).contains("hm=true"));
    let mut s = scenario(LADDER);
    at(&mut s, "/battle").as_object_mut().unwrap().insert("zz".into(), json!(1));
    assert_eq!(unsupported(&s), "the field zz, which has no mapping: battle.zz");
}

#[test]
fn refuses_a_play_whose_item_names_another_deck_index_or_sets_an_option_bit() {
    if no_tables_or_corpus() {
        return;
    }
    for (mask, bits, shown) in [(0x3f << 22, 7 << 22, "deck index field 7"), (0x7 << 4, 1 << 4, "option field 1")] {
        let mut s = scenario(LADDER);
        let item = at(&mut s, "/cmd/0/c/sel/pd").as_i64().unwrap() as i32;
        *at(&mut s, "/cmd/0/c/sel/pd") = json!((item & !mask) | bits);
        let message = unsupported(&s);
        assert!(message.starts_with("a play whose packed item is not one its deck card can carry"));
        assert!(message.contains(shown), "{message}");
    }
}

#[test]
fn a_survey_lists_every_refusal_and_reads_on() {
    if no_tables_or_corpus() {
        return;
    }
    let mut s = scenario(LADDER);
    *at(&mut s, "/battle/hm") = json!(true);
    *at(&mut s, "/cmd/0/ct") = json!(124);
    let inputs: Vec<String> = survey(&s).into_iter().map(|r| r.input).collect();
    assert_eq!(inputs, vec!["hm=true".to_owned(), "cmd[0].ct".to_owned()]);
}

#[test]
fn reads_the_npcs_side_deck_and_towers_from_its_rows() {
    if no_tables_or_corpus() {
        return;
    }
    let tables = tables();
    let mut reader = ReplayScenario::new(tables, ScenarioShape::Replay);
    let plan = reader.translate(JNode::new(&scenario(TRAINING))).expect("plan");
    let npc = plan.hidden_side as usize;
    assert_eq!(plan.accounts[npc], [-1, -1]);
    assert_eq!(plan.towers[npc], Towers {
        spawn_group: NPC_TOWERS.to_owned(),
        king_level: plan.towers[npc].king_level,
        level: 1,
    });
    assert_eq!(plan.slot_flags[npc], vec![0; plan.decks[npc].len()]);
    assert!(
        reader.mapping()[&format!("battle.{}", replay_format::NPC_FIELD)].starts_with("consumed:")
    );
}

#[test]
fn refuses_an_npc_flag_other_than_false() {
    if no_tables_or_corpus() {
        return;
    }
    let mut s = scenario(TRAINING);
    *at(&mut s, "/battle/NPC_f") = json!(true);
    let inputs: Vec<String> = survey(&s).into_iter().map(|r| r.input).collect();
    assert_eq!(inputs, vec!["battle.NPC_f=true".to_owned()]);
}

#[test]
fn refuses_training_without_an_npc() {
    if no_tables_or_corpus() {
        return;
    }
    let mut s = scenario(TRAINING);
    let battle = at(&mut s, "/battle").as_object_mut().unwrap();
    battle.remove("NPC");
    battle.remove("NPC_f");
    let features: Vec<String> = survey(&s).into_iter().map(|r| r.feature).collect();
    assert!(
        features.iter().any(|f| f.contains("without an NPC")),
        "{features:?}"
    );
}
