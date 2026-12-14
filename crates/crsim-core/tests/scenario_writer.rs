//! ScenarioWriter against the recorded documents: every corpus plan written byte for byte as
//! scenario_writer/written.tsv.zst holds it, each written plan read back the same, and a replayed
//! gen battle's `plan(battle)` written as its scenario.

mod replay_support;

use std::path::PathBuf;

use crsim_core::battle::data::failure::Failure;
use crsim_core::battle::replay::json_text::json_text;
use crsim_core::battle::replay::replay_battle;
use crsim_core::battle::replay::scenario_plan::ScenarioPlan;
use crsim_core::battle::replay::scenario_writer::ScenarioWriter;
use crsim_core::battle::unit::standard1v1_battle::{DEFAULT_LEVEL, Standard1v1Battle};
use crsim_tables::JNode;
use replay_support::*;
use serde_json::Value;

/// One recorded line: the case, `doc`/`reader`/`writer`, and the document or the refusal's text.
struct Written {
    case: String,
    kind: String,
    payload: String,
}

fn written_path() -> PathBuf {
    fixtures().join("scenario_writer/written.tsv.zst")
}

/// Whether the tables, the corpus or written.tsv.zst are absent, printing the skip line if so.
fn no_written() -> bool {
    no_tables_or_corpus() || missing(&written_path())
}

fn recorded() -> Vec<Written> {
    let path = written_path();
    let bytes = zstd::decode_all(std::fs::File::open(&path).expect("written.tsv.zst")).expect("zstd");
    let text = String::from_utf8(bytes).expect("utf-8");
    text.lines()
        .map(|line| {
            let mut parts = line.splitn(3, '\t');
            let mut next = || parts.next().expect("three tab-separated fields").to_owned();
            Written { case: next(), kind: next(), payload: next() }
        })
        .collect()
}

fn writer() -> ScenarioWriter {
    ScenarioWriter::new(tables())
}

fn error_text(class: &str, message: &str) -> String {
    format!("{class}: {message}")
}

fn refusal(f: &Failure) -> String {
    error_text(f.error_class(), f.message())
}

fn text(document: &Value) -> String {
    json_text(JNode::new(document))
}

/// The recorded plans the writer writes, by case.
fn written_plans() -> Vec<(Written, ScenarioPlan)> {
    let mut out = Vec::new();
    for line in recorded() {
        if line.kind == "doc" {
            let plan = translate(&scenario(&line.case)).expect("the reader translates a written case");
            out.push((line, plan));
        }
    }
    out
}

#[test]
fn every_corpus_plan_is_written_as_recorded() {
    if no_written() {
        return;
    }
    let lines = recorded();
    let mut differing = Vec::new();
    let mut counts = [0; 3];
    for line in &lines {
        let got = match translate(&scenario(&line.case)) {
            Err(e) => ("reader", error_text(e.error_class(), &e.message())),
            Ok(plan) => match writer().write(&plan) {
                Ok(document) => ("doc", text(&document)),
                Err(f) => ("writer", refusal(&f)),
            },
        };
        let expected = if line.kind == "doc" {
            line.payload.clone()
        } else {
            serde_json::from_str::<String>(&line.payload).expect("a JSON string")
        };
        counts[["doc", "reader", "writer"].iter().position(|k| *k == line.kind).expect("a kind")] += 1;
        if got.0 != line.kind || got.1 != expected {
            differing.push(format!("{}: {} {}", line.case, got.0, &got.1[..got.1.len().min(200)]));
        }
    }
    assert_eq!(lines.len(), 175, "the corpus's 75 refs and 100 gen cases");
    assert_eq!(counts, [155, 0, 20], "155 written, 20 refused by the writer");
    assert!(differing.is_empty(), "written unlike the recorded documents: {differing:#?}");
}

#[test]
fn a_written_plan_reads_back_as_the_same_plan() {
    if no_written() {
        return;
    }
    let mut differing = Vec::new();
    for (line, plan) in written_plans() {
        let document = writer().write(&plan).expect("a recorded document writes");
        let reread: Value = serde_json::from_str(&text(&document)).expect("json");
        match translate(&reread) {
            Ok(read) if read == plan => {}
            Ok(read) => differing.push(format!("{}: {read:?}", line.case)),
            Err(e) => differing.push(format!("{}: {e}", line.case)),
        }
    }
    assert!(differing.is_empty(), "read back differently: {differing:#?}");
}

/// The gen case's battle replayed as RandomBattle played it: to the horizon or its end.
fn replayed(plan: &ScenarioPlan) -> Standard1v1Battle {
    let mut battle = replay_battle::build(tables(), plan).expect("the battle builds");
    while battle.battle.tick() < GEN_HORIZON && !battle.is_over() {
        battle.step();
    }
    battle
}

const GEN_HORIZON: i32 = 9600;

/// Every `GEN_STRIDE`th gen case: a replayed battle costs seconds at the test profile.
const GEN_STRIDE: usize = 10;

#[test]
fn a_replayed_gen_battles_plan_is_written_as_its_scenario() {
    if no_written() {
        return;
    }
    let mut checked = 0;
    let mut differing = Vec::new();
    let generated: Vec<_> =
        written_plans().into_iter().filter(|(line, _)| line.case.starts_with("gen/")).collect();
    for (line, plan) in generated.into_iter().step_by(GEN_STRIDE) {
        let battle = replayed(&plan);
        let planned = writer().plan(&battle, DEFAULT_LEVEL, &plan.arenas).expect("the battle plans");
        if planned != plan {
            differing.push(format!("{}: plan {planned:?}", line.case));
            continue;
        }
        let document = writer().write(&planned).expect("the plan writes");
        if text(&document) != line.payload {
            differing.push(format!("{}: document", line.case));
        }
        checked += 1;
    }
    assert!(differing.is_empty(), "planned unlike the scenario: {differing:#?}");
    assert_eq!(checked, 10);
}

#[test]
fn a_battle_outside_a_match_is_refused_naming_why() {
    if no_tables_or_corpus() {
        return;
    }
    let battle = Standard1v1Battle::standard(tables()).expect("battle");
    let arenas = translate(&scenario(LADDER)).expect("plan").arenas;
    let refused = writer().plan(&battle, DEFAULT_LEVEL, &arenas).expect_err("refused");
    assert_eq!(refused.error_class(), "UnsupportedOperation");
    assert!(refused.message().contains("a battle outside a match"));
}

#[test]
fn a_side_without_an_arena_or_with_an_unknown_one_is_refused() {
    if no_tables_or_corpus() {
        return;
    }
    let mut plan = translate(&scenario("gen/gen-000")).expect("plan");
    plan.arenas[1] = None;
    let refused = writer().write(&plan).expect_err("refused");
    assert_eq!(refusal(&refused).split(':').next(), Some("IllegalArgument"));
    assert!(refused.message().contains("no arena named for side 1"));
    plan.arenas[1] = Some("NoSuchArena".to_owned());
    assert!(writer().write(&plan).expect_err("refused").message().contains("NoSuchArena is no row"));
}

#[test]
fn an_end_tick_is_written_after_the_seed_and_time() {
    if no_tables_or_corpus() {
        return;
    }
    let plan = translate(&scenario("gen/gen-000")).expect("plan");
    let document = writer().write_until(&plan, 1400).expect("written");
    let keys: Vec<&String> = document.as_object().expect("object").keys().take(4).collect();
    assert_eq!(keys, ["rndSeed", "time", "endTick", "battle"]);
    assert_eq!(document["endTick"], 1400);
}

/// 20261128-123411: a native 2v2 (TeamVsTeam, under its event) replay.
fn team_replay() -> Option<Value> {
    recorded_or_skip("references/16.635.8-2v2/battles/20261128-123411/scenario.json")
}

/// 123411's plan with every deck known. Gotcha: its capture's observer_side hides the other team
/// in the plan, which the writer refuses, though the server replay lists all 4 decks.
fn team_plan(native: &Value) -> ScenarioPlan {
    let mut plan = translate(native).expect("the reader translates 123411");
    for side in 0..4 {
        let sp = native["battle"][format!("deck{side}")]["sp"].as_array().expect("sp");
        assert!(sp.iter().all(|card| card.get("d").is_some()), "deck{side} lists every card");
    }
    plan.hidden_side = ScenarioPlan::NONE_HIDDEN;
    plan
}

#[test]
fn a_written_2v2_plan_reads_back_as_the_same_plan() {
    let Some(native) = team_replay() else { return };
    let plan = team_plan(&native);
    assert_eq!(plan.decks.len(), 4);
    let document = writer().write(&plan).expect("written");
    let reread: Value = serde_json::from_str(&text(&document)).expect("json");
    assert_eq!(translate(&reread).expect("read back"), plan);
}

#[test]
fn a_written_2v2_plan_holds_the_native_fields_the_plan_carries() {
    let Some(native) = team_replay() else { return };
    let plan = team_plan(&native);
    let written = writer().write(&plan).expect("written");
    let (n, w) = (&native["battle"], &written["battle"]);
    for field in ["gamemode", "plt", "t1s", "t2s"] {
        assert_eq!(w[field], n[field], "battle.{field}");
    }
    assert_eq!(w["hbd"].as_array().map(Vec::len), Some(4));
    assert_eq!(w["hbd"].as_array().map(Vec::len), n["hbd"].as_array().map(Vec::len));
    // Gotcha: deck `l` and kt are not compared; Friendly's CardLevelAdjustment discards them on read.
    let cards = |deck: &Value| -> Vec<(Value, Value)> {
        let sp = deck["sp"].as_array().expect("sp");
        sp.iter().map(|c| (c["d"].clone(), c.get("el").cloned().unwrap_or(Value::from(0)))).collect()
    };
    for side in 0..4 {
        assert_eq!(cards(&w[format!("deck{side}")]), cards(&n[format!("deck{side}")]), "deck{side} d/el");
        assert_eq!(w[format!("deck{side}")]["sc"][0]["d"], n[format!("deck{side}")]["sc"][0]["d"], "deck{side} sc.d");
        for id in ["accountID.hi", "accountID.lo"] {
            let avatar = format!("avatar{side}");
            assert_eq!(w[&avatar][id], n[&avatar][id], "{avatar}.{id}");
        }
    }
}
