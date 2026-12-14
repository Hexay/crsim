//! The game modes the Ladder match plays beyond the Ladder row (ModeGate), on a corpus Ladder
//! replay and the native Showdown_Friendly recording 20261128-124018 (game mode type 16, tps 0,
//! Friendly levels).

mod replay_support;

use std::path::Path;
use std::sync::Arc;

use crsim_core::battle::r#match::ladder_match::GAME_MODE;
use crsim_core::battle::replay::mode_gate::BATTLE_TIMELINES;
use crsim_core::battle::replay::replay_battle;
use crsim_core::battle::replay::replay_scenario::{
    CARD_LEVEL_MIN_UNDER_FRIENDLY, GAME_MODES, ReplayScenario, TOWER_LEVEL_UNDER_FRIENDLY,
};
use crsim_core::battle::replay::scenario_plan::ScenarioPlan;
use crsim_core::battle::replay::scenario_shape::ScenarioShape;
use crsim_core::battle::unit::standard1v1_battle::Standard1v1Battle;
use crsim_tables::JNode;
use crsim_tables::battle::data::game_tables::GameTables;
use replay_support::*;
use serde_json::{Value, json};

const SHOWDOWN: &str = "references/16.635.8/battles/20261128-124018/scenario.json";
const CHALLENGE: &str = "Challenge_AllCards_EventDeck_NoSet";

/// A Ladder replay under the Ladder header (gmt 1, lvlcap 0, trail 170000000); LADDER is Path of
/// Legends'.
fn knight() -> Value {
    scenario("refs/20261128-040615")
}

fn in_mode_of(tables: &GameTables, mut scenario: Value, mode: &str) -> Value {
    let index = tables.table(GAME_MODES).unwrap().row(mode).unwrap().index();
    *at(&mut scenario, "/battle/gamemode") = json!(72_000_000 + index);
    scenario
}

fn in_mode(scenario: Value, mode: &str) -> Value {
    in_mode_of(tables(), scenario, mode)
}

/// Whether the Showdown_Friendly recording or the tables are absent, printing the skip line if so.
fn no_showdown() -> bool {
    no_tables() || missing(&data().join(SHOWDOWN))
}

/// The Showdown_Friendly recording under `mode` with the given tps.
fn friendly_event(mode: &str, tps: i32) -> Value {
    let path = data().join(SHOWDOWN);
    let mut s: Value = serde_json::from_slice(&std::fs::read(path).expect("scenario")).expect("json");
    *at(&mut s, "/battle/tps") = json!(tps);
    in_mode(s, mode)
}

fn features_of(tables: &Arc<GameTables>, scenario: &Value) -> Vec<String> {
    let mut reader = ReplayScenario::new(tables, ScenarioShape::Replay);
    reader.survey(JNode::new(scenario)).into_iter().map(|r| r.feature).collect()
}

fn features(scenario: &Value) -> Vec<String> {
    features_of(tables(), scenario)
}

fn inputs(scenario: &Value) -> Vec<String> {
    survey(scenario).into_iter().map(|r| r.input).collect()
}

fn as_ladder(plan: &ScenarioPlan) -> ScenarioPlan {
    ScenarioPlan { game_mode: GAME_MODE.to_owned(), ..plan.clone() }
}

fn outcomes(battle: &Standard1v1Battle) -> Vec<String> {
    battle.book.plays.iter().map(|p| {
        let r = p.result.as_ref().expect("a result");
        format!("{} {} {} {},{}", p.name, p.tick, r.code, r.x, r.y)
    }).collect()
}

#[test]
fn plays_a_ladder_variant_as_the_ladder_battle() {
    if no_tables_or_corpus() {
        return;
    }
    for mode in ["Ladder_Classic", "Goblin_Ladder", "Showdown_Ladder", "Ladder_GoldRush"] {
        let ladder = translate(&knight()).expect("plan");
        let scenario = in_mode(knight(), mode);
        assert!(survey(&scenario).is_empty(), "{mode}");
        let plan = translate(&scenario).expect("plan");
        assert_eq!(plan.game_mode, mode);
        assert_eq!(as_ladder(&plan), ladder);
        let mut variant = replay_battle::build(tables(), &plan).expect("battle");
        let mut played = replay_battle::build(tables(), &ladder).expect("battle");
        for _ in 0..400 {
            variant.step();
            played.step();
        }
        let (v, p) = (variant.ladder().expect("match"), played.ladder().expect("match"));
        assert_eq!(v.game_mode, mode);
        assert_eq!(v.timeline.row(), p.timeline.row());
        assert!(!outcomes(&variant).is_empty());
        assert_eq!(outcomes(&variant), outcomes(&played));
    }
}

#[test]
fn refuses_a_ladder_variant_on_a_header_no_battle_has_established() {
    if no_tables_or_corpus() {
        return;
    }
    let mut s = in_mode(knight(), "Goblin_Ladder");
    *at(&mut s, "/battle/trail") = json!(170_000_042);
    *at(&mut s, "/battle/tps") = json!(0);
    assert_eq!(inputs(&s), ["tps=0", "trail=170000042"]);
}

#[test]
fn reads_showdown_friendly_under_its_event_at_the_friendly_levels_with_tps_0() {
    if no_showdown() {
        return;
    }
    let mut mapping = ReplayScenario::new(tables(), ScenarioShape::Replay);
    let s = friendly_event("Showdown_Friendly", 0);
    assert!(mapping.survey(JNode::new(&s)).is_empty());
    let plan = mapping.translate(JNode::new(&s)).expect("plan");
    assert_eq!(plan.game_mode, "Showdown_Friendly");
    assert!(plan.towers.iter().all(|t| t.king_level == t.level), "{:?}", plan.towers);
    let m = mapping.mapping();
    assert_eq!(m["gmt"], "pinned: 16");
    assert_eq!(m["tps"], "pinned: 0");
    assert_eq!(m["cardlvlmin"], CARD_LEVEL_MIN_UNDER_FRIENDLY);
    assert_eq!(m["battle.deckN.sc[0].l"], TOWER_LEVEL_UNDER_FRIENDLY);
}

#[test]
fn refuses_showdown_friendly_without_an_event_or_at_tps_1() {
    if no_showdown() {
        return;
    }
    let mut no_event = friendly_event("Showdown_Friendly", 0);
    let battle = at(&mut no_event, "/battle").as_object_mut().unwrap();
    battle.remove("event");
    battle.insert("gmt".into(), json!(1));
    battle.insert("te".into(), json!(-1));
    battle.insert("trail".into(), json!(170_000_000));
    battle.insert("tps".into(), json!(1));
    let found = features(&no_event);
    assert!(found.iter().any(|f| f.contains("Showdown_Friendly without an event")), "{found:?}");
    assert_eq!(inputs(&friendly_event("Showdown_Friendly", 1)), ["tps=1"]);
}

#[test]
fn plays_a_friendly_with_no_event_only_at_a_header_native_playback_established() {
    // Natives 025216 (gmt 3, trail -1, te -1) and 024809 (gmt 4, trail 170000028, te 781106): trail and te carried.
    if no_showdown() {
        return;
    }
    let mut s = friendly_event("Friendly", 1);
    let battle = at(&mut s, "/battle").as_object_mut().unwrap();
    battle.remove("event");
    for (k, v) in [("gmt", json!(3)), ("trail", json!(-1)), ("te", json!(-1))] {
        battle.insert(k.into(), v);
    }
    assert!(survey(&s).is_empty(), "{:?}", survey(&s));
    for (k, v) in [("gmt", json!(4)), ("trail", json!(170_000_028)), ("te", json!(781_106))] {
        *at(&mut s, &format!("/battle/{k}")) = v;
    }
    assert!(survey(&s).is_empty(), "{:?}", survey(&s));
    *at(&mut s, "/battle/gmt") = json!(1);
    assert!(features(&s).iter().any(|f| f.contains("Friendly without an event")), "{:?}", features(&s));
}

#[test]
fn plays_an_event_deck_challenge_as_the_challenge() {
    if no_showdown() {
        return;
    }
    let challenge = translate(&friendly_event(CHALLENGE, 2)).expect("plan");
    for mode in ["Event_NewArena1", "Evo_Firecracker_Challenge", "EventDeck_Drill_Launch", "Challenge_AllCards_EventDeck"] {
        let s = friendly_event(mode, 2);
        assert!(survey(&s).is_empty(), "{mode}: {:?}", survey(&s));
        let plan = translate(&s).expect("plan");
        assert_eq!(ScenarioPlan { game_mode: CHALLENGE.to_owned(), ..plan }, challenge, "{mode}");
    }
}

#[test]
fn f3_plays_a_mode_on_a_plain_timeline_and_refuses_one_with_summoner_events() {
    // Crafted 16.635.8-crafted references match each of these.
    if no_tables_or_corpus() {
        return;
    }
    for mode in ["DoubleElixir_Ladder", "TripleElixir_Ladder", "7xElixir_Ladder", "RampUpElixir_Ladder", "Overtime_Ladder"] {
        assert_eq!(features(&in_mode(knight(), mode)), Vec::<String>::new(), "{mode}");
    }
    let found = features(&in_mode(knight(), "All_Random"));
    assert!(found.iter().any(|f| f.contains("on the battle timeline AllRandom")), "{found:?}");
    assert!(found.iter().any(|f| f.contains("native recording of a AllRandom battle")), "{found:?}");
}

#[test]
fn f6_plays_crown_rush_whose_extra_crowns_leave_the_battle_alone() {
    if no_tables_or_corpus() {
        return;
    }
    assert_eq!(features(&in_mode(knight(), "Ladder_CrownRush")), Vec::<String>::new());
}

#[test]
fn f4_deals_the_modes_forced_card_into_each_opening_hand() {
    // Native hands of crafted 091349; under Bomber (no forced card) the same replay deals Ladder's.
    let Some(void) = recorded_or_skip("references/16.635.8-crafted/battles/20261129-091349/scenario.json") else {
        return;
    };
    let hands = |s: &Value| {
        assert!(survey(s).is_empty(), "{:?}", survey(s));
        let battle = replay_battle::build(tables(), &translate(s).expect("plan")).expect("battle");
        let m = battle.ladder().expect("match");
        [m.side(0).hand.slots(), m.side(1).hand.slots()]
    };
    assert_eq!(hands(&void), [[7, 5, 0, 4], [3, 0, 6, 5]]);
    assert_eq!(hands(&in_mode(void, "EventDeck_BomberEVO_Launch")), [[1, 0, 2, 3], [0, 7, 3, 5]]);
}

/// The tables copied into a fresh folder with one table's rows edited.
fn altered(name: &str, table: &str, edit: impl FnOnce(&mut serde_json::Map<String, Value>)) -> Arc<GameTables> {
    let source = tables_dir();
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("game_mode_gate_{name}"));
    let _ = std::fs::remove_dir_all(&folder);
    copy_tree(&source, &folder);
    let file = folder.join(format!("{table}.json"));
    let mut document: Value = serde_json::from_slice(&std::fs::read(&file).expect("table")).expect("json");
    let key = if document.get("rows").is_some() { "rows" } else { table };
    edit(document[key].as_object_mut().expect("rows"));
    std::fs::write(&file, serde_json::to_vec(&document).expect("json")).expect("write");
    Arc::new(GameTables::load(&folder).expect("altered tables"))
}

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("folder");
    for entry in std::fs::read_dir(from).expect("folder") {
        let path = entry.expect("entry").path();
        let target = to.join(path.file_name().expect("name"));
        if path.is_dir() {
            copy_tree(&path, &target);
        } else {
            std::fs::copy(&path, target).expect("copy");
        }
    }
}

#[test]
fn runs_the_modes_own_timeline_when_its_row_equals_ladders_timeline() {
    if no_tables_or_corpus() {
        return;
    }
    let altered = altered("timeline", BATTLE_TIMELINES, |rows| {
        let mut columns = rows["Default"]["columns"].clone();
        columns["Name"] = json!("DoubleElixir");
        rows["DoubleElixir"]["columns"] = columns;
    });
    let s = in_mode_of(&altered, knight(), "DoubleElixir_Ladder");
    assert!(ReplayScenario::new(&altered, ScenarioShape::Replay).survey(JNode::new(&s)).is_empty());
    let plan = ReplayScenario::new(&altered, ScenarioShape::Replay).translate(JNode::new(&s)).expect("plan");
    let battle = replay_battle::build(&altered, &plan).expect("battle");
    assert_eq!(battle.ladder().expect("match").timeline.row().name, "DoubleElixir");
}

#[test]
fn the_match_loads_the_timeline_of_its_game_mode() {
    if no_tables_or_corpus() {
        return;
    }
    let deck = translate(&knight()).expect("plan").decks[0].clone();
    let decks = [deck.clone(), deck.clone()];
    let slots = vec![vec![0; deck.len()]; 2];
    let none = ScenarioPlan::none_excluded();
    let mut mode = Standard1v1Battle::standard(tables()).expect("battle");
    mode.start_ladder_match_in_mode(&decks, &[0, 0], &slots, &none, "7xElixir_Ladder").expect("match");
    let mut ladder = Standard1v1Battle::standard(tables()).expect("battle");
    ladder.start_ladder_match(&decks, [0, 0], &slots, &none).expect("match");
    let (m, l) = (mode.ladder().expect("match"), ladder.ladder().expect("match"));
    assert_eq!(m.timeline.row().name, "7xElixir");
    assert_ne!(m.timeline.row().full_bar_ms, l.timeline.row().full_bar_ms);
}

#[test]
fn refuses_a_ladder_variant_whose_row_differs_in_a_battle_column() {
    if no_tables_or_corpus() {
        return;
    }
    let altered = altered("column", GAME_MODES, |rows| {
        rows["Ladder_Classic"]["columns"]["NoDraws"] = json!(false);
    });
    let s = in_mode_of(&altered, knight(), "Ladder_Classic");
    assert_eq!(
        features_of(&altered, &s),
        ["the game mode Ladder_Classic, whose NoDraws differs from the Ladder row's"]
    );
}

#[test]
fn refuses_two_versus_two_and_a_global_buff() {
    if no_tables_or_corpus() || no_showdown() {
        return;
    }
    let found = features(&in_mode(knight(), "Ladder_TeamVsTeam"));
    assert!(
        found.contains(&"the game mode Ladder_TeamVsTeam, whose Players differs from the Ladder row's".to_owned()),
        "{found:?}"
    );
    let found = features(&friendly_event("Event_GlobalCurse", 2));
    assert_eq!(found, ["the game mode Event_GlobalCurse, whose GlobalBuff differs from the Ladder row's"]);
}

#[test]
fn f9_gives_every_character_and_tower_the_modes_global_buff() {
    // Crafted 16.635.8-crafted Rage_Ladder references match this.
    if no_tables_or_corpus() {
        return;
    }
    let raged = |mode: &str| {
        let s = in_mode(knight(), mode);
        assert!(survey(&s).is_empty(), "{mode}: {:?}", survey(&s));
        let mut battle = replay_battle::build(tables(), &translate(&s).expect("plan")).expect("battle");
        for _ in 0..400 {
            battle.step();
        }
        let w = &battle.world;
        let carriers: Vec<_> = w.holder.entities().iter().copied()
            .filter(|&e| w.as_ch(e).is_some() || w.as_tower(e).is_some()).collect();
        assert!(carriers.iter().any(|&e| w.as_ch(e).is_some()), "{mode}: no character");
        (carriers.iter().filter(|&&e| w.we(e).buffs.carries("RageModeRage")).count(), carriers.len())
    };
    let (carrying, all) = raged("Rage_Ladder");
    assert_eq!(carrying, all);
    assert_eq!(raged(GAME_MODE).0, 0);
}
