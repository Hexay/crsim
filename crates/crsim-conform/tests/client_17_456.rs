//! The 17.456 tables end to end: the loader, the named refusals and the replay-document pins.
//! Tables: `CRSIM_TABLES_17456` or ~/.crsim/tables/17.456.261204 (see common); skipped without them.

mod common;

use std::path::PathBuf;
use std::sync::Arc;

use crsim_conform::census::CensusBinding;
use crsim_core::battle::data::action_rows::ActionRows;
use crsim_core::battle::data::battle_records::BattleRecords;
use crsim_core::battle::data::filter_records::FilterRecords;
use crsim_core::battle::data::game_versions;
use crsim_core::battle::replay::command_types::CommandTypes;
use crsim_core::battle::replay::replay_scenario::ReplayScenario;
use crsim_core::battle::unit::battle_world::BattleWorld;
use crsim_tables::battle::data::game_tables::GameTables;
use crsim_tables::jnode::JNode;
use serde_json::{Value, json};

fn tables_17() -> Option<Arc<GameTables>> {
    common::tables(Some("CRSIM_TABLES_17456"), game_versions::DATA_17_456_261204)
}

fn tables_16() -> Option<Arc<GameTables>> {
    common::tables(None, game_versions::DATA_16_635_8)
}

/// Gives a 16.635 document the three fields 17.456 replays add, and the 17.456 capture label.
fn as_17_456(s: &mut Value, tables: &GameTables, summary: Value, wheel: i32) {
    s["input_summary"] = summary;
    for h in s["battle"]["hbd"].as_array_mut().expect("hbd") {
        h["rgptwhl"] = json!(wheel);
        h["rgptwhr"] = json!(-1);
    }
    s["capture"] = json!({
        "client_version": game_versions::CLIENT_17_456_261206,
        "content_version": tables.version(),
        "content_sha": tables.content_sha(),
    });
}

#[test]
fn new_rows_load_once_lifted() {
    let Some(tables) = tables_17() else { return };
    let records = BattleRecords::new(Arc::clone(&tables));
    assert!(records.card("BarbarianKing").is_ok(), "BarbarianKing is lifted");
    assert!(records.match_card("ArcherQueen_EV1").is_ok(), "ArcherQueen_EV1 is lifted");
    assert!(records.unit("ArcherQueen_EV1_Ranger").is_ok(), "its Rangers are lifted with it");
    for hog in ["HogRider", "Ram", "RoyalHog", "VoodooHog", "RoyalHog_EV1"] {
        records.unit(hog).expect(hog);
    }
    let quake = records.buff("Earthquake").expect("Earthquake");
    assert!(quake.per_hit.as_ref().expect("per hit").damages_hidden);
    records.buff("ElectroGiant_EV1_Pulse_Debuff").expect("ScaleExpression is presentation");
    assert!(records.card("Knight").is_ok() && records.unit("Knight").is_ok() && records.buff("Rage").is_ok());
}

#[test]
fn per_hit_buffs_read_their_descriptors() {
    let (Some(tables), Some(old)) = (tables_17(), tables_16()) else { return };
    let records = BattleRecords::new(tables);
    let tornado = records.buff("Tornado").expect("Tornado");
    let p = tornado.per_hit.as_ref().expect("per hit");
    assert_eq!((p.damage, p.tower_damage, p.heal), (33, 9, 0));
    let pekka = records.buff("PekkaEV1_HealMin").expect("PekkaEV1_HealMin");
    assert_eq!((pekka.per_hit.as_ref().expect("per hit").heal, pekka.allowed_over_heal_percent), (66, 150));
    let old = BattleRecords::new(old);
    assert!(old.buff("Tornado").expect("Tornado").per_hit.is_none());
}

#[test]
fn split_buff_checker_reads_as_16_635s() {
    let (Some(tables), Some(old)) = (tables_17(), tables_16()) else { return };
    let records = FilterRecords::new();
    let required = |tables: &GameTables| {
        records.filter(tables, "IceWizardHero_resolver_filter").expect("filter").require_buffs_from_asker
    };
    let want: Vec<&str> = vec!["IceWizardHeroCold", "IceWizardHeroSlow"];
    assert!(required(&tables).iter().map(String::as_str).eq(want.clone()));
    assert!(required(&old).iter().map(String::as_str).eq(want));
}

#[test]
fn timing_cut_actions_build_and_spawn_ticks_skip_the_countdown_on_17_456_only() {
    let (Some(tables), Some(old)) = (tables_17(), tables_16()) else { return };
    let build = |tables: Arc<GameTables>, name: &str| {
        let records = Arc::new(BattleRecords::new(Arc::clone(&tables)));
        let binding = CensusBinding { tables: &tables };
        let rows = ActionRows::new(Arc::clone(&tables), records);
        rows.build(name, &binding).map(drop).map_err(|e| e.message().to_owned())
    };
    for name in ["SuspiciousBush_SpawnBushGoblin", "Spawn_ChampionGuardCharge", "DarkPrinceHero_Mount_OnSpawn_Group"] {
        build(Arc::clone(&tables), name).expect(name);
    }
    for (tables, skips) in [(tables, true), (old, false)] {
        let mut world = BattleWorld::new(crsim_core::pathfinding::grid::tile_map::TileMap::standard_1v1());
        world.load(&tables).expect("loads");
        assert_eq!(world.holder.skip_spawn_tick_countdown, skips);
    }
}

#[test]
fn heals_read_base_value_and_heal_data() {
    let Some(tables) = tables_17() else { return };
    let records = Arc::new(BattleRecords::new(Arc::clone(&tables)));
    let rows = ActionRows::new(Arc::clone(&tables), records);
    let build = |name: &str| rows.build(name, &CensusBinding { tables: &tables }).map(drop).map_err(|e| e.message().to_owned());
    for name in [
        "MiniPekka_hero_heal",
        "BarbLogHero_heal",
        "Tombstone_hero_ResetHealthValue",
        "Assassin_2026_kill_heal",
        "Miner_crazy_2_heal_crown_tower",
    ] {
        build(name).expect(name);
    }
}

#[test]
fn a_capture_starts_an_unwaited_next_action() {
    let Some(tables) = tables_17() else { return };
    let records = Arc::new(BattleRecords::new(Arc::clone(&tables)));
    let rows = ActionRows::new(Arc::clone(&tables), records);
    rows.build("SnowballSpell_EV1_capture_unit", &CensusBinding { tables: &tables })
        .map(drop)
        .map_err(|e| e.message().to_owned())
        .expect("NextAction with NextActionWait false");
}

#[test]
fn the_device_alias_plays_as_17_456() {
    if !common::present(&reference_path()) {
        return;
    }
    let Some(tables) = common::tables(None, game_versions::DATA_17_456_261206) else { return };
    assert_eq!(tables.content_sha(), "dacb419a3fe62e06421eb1b1c7567778d7f0e85c");
    let records = BattleRecords::new(Arc::clone(&tables));
    assert_eq!(tables.version(), "17.456.261206");
    records.unit("ArcherQueen_EV1_Ranger").expect("a 17.456 unit");
    translate(&as_17_doc(&tables, json!([]), -1), &tables).expect("a device-content doc");
}

#[test]
fn world_loads_with_unpublished_flags() {
    let Some(tables) = tables_17() else { return };
    let mut world = BattleWorld::new(crsim_core::pathfinding::grid::tile_map::TileMap::standard_1v1());
    world.load(&tables).expect("loads");
    assert!(world.skip_kamikaze_on_discarded_hit);
    assert!(world.movement_globals.reset_charge_during_pushback_when_movement_disabled);
}

fn reference_path() -> PathBuf {
    common::data_dir().join("references/16.635.8/battles/20261128-081046/scenario.json")
}

fn reference_scenario() -> Value {
    serde_json::from_slice(&std::fs::read(reference_path()).expect("scenario")).expect("JSON")
}

fn npc_reference(edit: impl Fn(&mut Value)) -> Value {
    let mut s = reference_scenario();
    s["cmd"] = json!([]);
    edit(&mut s);
    s
}

fn as_17_doc(tables: &GameTables, summary: Value, wheel: i32) -> Value {
    npc_reference(|s| as_17_456(s, tables, summary.clone(), wheel))
}

fn translate(doc: &Value, tables: &Arc<GameTables>) -> Result<(), String> {
    ReplayScenario::replay(tables).translate(JNode::new(doc)).map(drop).map_err(|e| e.into_refusal().message().to_owned())
}

#[test]
fn replay_docs_of_17_456_translate_with_pins() {
    if !common::present(&reference_path()) {
        return;
    }
    let Some(tables) = tables_17() else { return };
    translate(&as_17_doc(&tables, json!([]), -1), &tables).expect("a 17.456 doc at battle start");
    let entry = json!({"idHi": 17, "idLo": 987654321, "had_any_drags": true});
    translate(&as_17_doc(&tables, json!([entry, entry]), -1), &tables).expect("input telemetry is ignored");
    for (summary, path) in [
        (json!([{"idHi": 17, "idLo": 987654321, "x": 1}]), "input_summary[0].x"),
        (json!([{"idHi": 17, "idLo": "987654321"}]), "input_summary[0].idLo (STRING)"),
        (json!([987654321]), "input_summary[0] (NUMBER)"),
    ] {
        let refused = translate(&as_17_doc(&tables, summary, -1), &tables).expect_err("refused");
        assert!(refused.contains(path) && !refused.contains("987654321"), "{refused}");
    }
    let wheel = translate(&as_17_doc(&tables, json!([]), 3), &tables).expect_err("refused");
    assert!(wheel.contains("rgptwhl other than -1"), "{wheel}");
    let mut played = as_17_doc(&tables, json!([]), -1);
    played["cmd"] = reference_scenario()["cmd"].clone();
    for version in game_versions::CLIENT_17_456_261206_DATA {
        let types = CommandTypes::of(Some(version)).expect("17.456 types");
        assert_eq!((types.play, types.ability), (153, 189), "{version}");
    }
    translate(&played, &tables).expect("17.456 plays are ct 153");
    played["cmd"][0]["c"]["drag"] = json!(true);
    translate(&played, &tables).expect("a play's drag is ignored");
    played["cmd"][0]["c"]["drag"] = json!(1);
    let drag = translate(&played, &tables).expect_err("refused");
    assert!(drag.contains("cmd[0].c.drag (NUMBER)"), "{drag}");
    played["cmd"][0]["c"]["drag"] = json!(true);
    played["cmd"][0]["ct"] = json!(7);
    let unknown = translate(&played, &tables).expect_err("refused");
    assert!(unknown.contains("the command type 7"), "{unknown}");
}

#[test]
fn replay_docs_of_16_635_still_refuse_the_17_456_fields() {
    if !common::present(&reference_path()) {
        return;
    }
    let Some(tables) = tables_16() else { return };
    let doc = npc_reference(|s| s["input_summary"] = json!([]));
    let message = translate(&doc, &tables).expect_err("refused");
    assert!(message.contains("the field input_summary, which has no mapping"), "{message}");
    let echoed = npc_reference(|s| {
        s["srq"] = json!([987654321, 42]);
        s["battle"]["avatar0"]["idLo"] = json!(987654321);
    });
    let echoed = translate(&echoed, &tables).expect_err("refused");
    assert!(echoed.contains("srq=[#,42]"), "a doc's account id is masked wherever echoed: {echoed}");
    let mut doc = reference_scenario();
    doc["cmd"][0]["c"]["drag"] = json!(true);
    let message = translate(&doc, &tables).expect_err("refused");
    assert!(message.contains("the field drag, which has no mapping"), "{message}");
    translate(&npc_reference(|_| ()), &tables).expect("the unedited reference");
}
