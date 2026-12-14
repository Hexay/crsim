//! The replay formats and command types of each data version, plus ReplayScenario's item checks
//! and LadderMatch::slot_holds on the shipped tables.

mod replay_support;

use crsim_core::battle::data::battle_records::BattleRecords;
use crsim_core::battle::data::game_versions;
use crsim_core::battle::r#match::evolution_item::EvolutionItem;
use crsim_core::battle::r#match::ladder_match::LadderMatch;
use crsim_core::battle::r#match::variant_item::VariantItem;
use crsim_core::battle::replay::command_types::CommandTypes;
use crsim_core::battle::replay::replay_format::{self, ReplayFormat, V14_593_1, V16_635_1};
use crsim_core::battle::replay::replay_scenario::ReplayScenario;
use crsim_core::battle::replay::scenario_plan::Play;
use crsim_core::battle::replay::scenario_shape::ScenarioShape;
use replay_support::{no_tables, tables};

fn ignoring_version(format: &ReplayFormat, like: &ReplayFormat) -> bool {
    *format == ReplayFormat { data_version: format.data_version.clone(), ..like.clone() }
}

#[test]
fn reads_client_16_635_1s_replays_by_the_same_fields_and_the_excluded_evolutions() {
    for version in game_versions::CLIENT_16_635_1_DATA {
        let format = ReplayFormat::of(Some(version)).expect("format");
        assert_eq!(format.data_version, version);
        assert!(ignoring_version(format, &V16_635_1));
        assert!(format.excluded_evolutions && format.ladder_events && format.npc_battles);
        assert!(!format.battle_pins.contains_key(replay_format::CARD_LEVEL_MIN_FIELD));
        assert!(!format.battle_pins.contains_key(replay_format::SEB_FIELD));
        assert!(format.battle_carried.contains_key(replay_format::SEB_FIELD));
        let data = format.player_data.as_ref().expect("player data");
        assert!(data.ends_with(&[replay_format::TRAIL_PROGRESS_FIELD.to_owned(), replay_format::CPL_FIELD.to_owned()]));
    }
    assert!(!V14_593_1.excluded_evolutions && !V14_593_1.ladder_events);
}

#[test]
fn reads_generated_cases_by_the_14_593_1_fields() {
    for version in game_versions::CLIENT_16_635_1_DATA {
        let format = ReplayFormat::generated(Some(version)).expect("format");
        assert_eq!(format.data_version, version);
        assert!(ignoring_version(format, &V14_593_1));
    }
    assert_eq!(ReplayFormat::generated(Some("9.1.0")), None);
    assert_eq!(ReplayFormat::generated(None), None);
}

#[test]
fn command_types_of_each_data_version() {
    for version in game_versions::CLIENT_16_635_1_DATA {
        let types = CommandTypes::of(Some(version)).expect("types");
        assert_eq!(types.data_version, version);
        assert_eq!((types.play, types.ability), (153, 189));
        assert_eq!(types.describe(153), Some("a card play"));
        assert_eq!(types.describe(189), Some("an ability command"));
        assert_eq!(types.describe(124), None);
        assert_eq!(types.describe(178), None);
    }
    assert_eq!(CommandTypes::of(Some("9.1.0")), None);
    assert_eq!(CommandTypes::of(None), None);
}

#[test]
fn names_each_scenario_shape_by_its_id() {
    for shape in ScenarioShape::VALUES {
        assert_eq!(ScenarioShape::of(shape.id()).unwrap(), shape);
    }
    assert_eq!(ScenarioShape::of("x").unwrap_err().message(), "not a scenario shape: x");
}

fn play(item: i32) -> Play {
    Play {
        index: 3,
        given_tick: 200,
        run_tick: 220,
        side: 0,
        card: "Knight".to_owned(),
        level: 11,
        x: 0,
        y: 0,
        item,
        repeats: None,
        option: None,
        augmented: None,
    }
}

#[test]
fn checks_an_items_built_fields() {
    if no_tables() {
        return;
    }
    let records = BattleRecords::new(tables().clone());
    let knight = (*records.match_card("Knight").unwrap()).clone();
    let item = (1 << 22) | (10 << 10) | (1 << 19) | (2 << 7) | 1 | (3 << 28);
    let built = EvolutionItem { index: 0, field: 1, spell: knight, cost: 3, count: 1 };
    assert!(ReplayScenario::check_item(&play(item), 1, Some(&built), false).is_ok());
    let cheaper = EvolutionItem { cost: 2, ..built.clone() };
    let refused = ReplayScenario::check_item(&play(item), 1, Some(&cheaper), true).unwrap_err();
    assert!(refused.input.contains("where the simulator builds"), "{}", refused.input);
    assert!(refused.feature.starts_with("a play whose packed item"), "{}", refused.feature);
    let recounted = EvolutionItem { count: 2, ..built.clone() };
    assert!(ReplayScenario::check_item(&play(item), 1, Some(&recounted), true).is_ok());
    let off_count = ReplayScenario::check_item(&play(item), 1, Some(&recounted), false).unwrap_err();
    assert!(off_count.feature.starts_with("a play whose packed item"), "{}", off_count.feature);
    assert_eq!(ReplayScenario::evolution_field(item), 1);
    let none = ReplayScenario::check_item(&play(item), 1, None, false).unwrap_err();
    assert_eq!(none.message(), format!("a play the simulator ran without building its deck card's item: cmd[3].c.sel.pd={item}"));
    let variant = VariantItem { index: 0, option: 1, spell: "x".into(), cost: 4, elixir_production_stop_time_ms: 0 };
    let item = (1 << 22) | (2 << 4) | (4 << 28);
    assert!(ReplayScenario::check_variant_item(&play(item), Some(&variant)).is_ok());
    assert!(ReplayScenario::depends_on_battle(&play(1), 0));
    assert!(!ReplayScenario::depends_on_battle(&play(0), 0));
}

#[test]
fn slot_holds_only_what_a_reference_holds() {
    if no_tables() {
        return;
    }
    let records = BattleRecords::new(tables().clone());
    assert!(LadderMatch::slot_holds(&records, "Knight", 1).unwrap());
    assert!(LadderMatch::slot_holds(&records, "Knight", 0).unwrap());
    assert!(!LadderMatch::slot_holds(&records, "MergeMaiden", 1).unwrap());
    assert!(!LadderMatch::slot_holds(&records, "Mirror", 3).unwrap());
}
