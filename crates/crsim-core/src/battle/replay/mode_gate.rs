//! Which game mode rows the Ladder match plays: those equal to the Ladder row in every column the
//! battle reads.

use std::collections::{BTreeMap, BTreeSet};

use crsim_tables::JNode;
use crsim_tables::battle::data::game_row::GameRow;
use crsim_tables::battle::data::game_tables::GameTables;
use serde_json::Value;

use super::replay_scenario::heist::{REPLACE_SPAWN_GROUPS, replaced_spawn_group};
use super::replay_scenario::{CARD_LEVEL_ADJUSTMENT, COLLECTION, DECK_SELECTION, EVENT_DECK, GAME_MODES};
use super::scenario_error::Scenario;
use crate::battle::data::battle_records::{
    BEST_OF_DECK_SELECTIONS, BEST_OF_GAME, DRAFT_DECK_SELECTIONS, FIXED_DECK_ORDER, FORCED_CARD_IN_OPENING_HAND, GLOBAL_BUFF, MIRROR_DECK, PICK_DECK_SELECTION, SPAWN_COLUMNS,
};
use crate::battle::r#match::ladder_match::{GAME_MODE as LADDER_GAME_MODE, TEAM_VS_TEAM};

pub const BATTLE_TIMELINES: &str = "battle_timelines";

pub const BATTLE_TIMELINE: &str = "BattleTimeline";

pub const PRESENTATION: [&str; 16] = [
    "Name",
    "Icon",
    "TID",
    "DescriptionTID",
    "ClanWarDescription",
    "POLDescriptionID",
    "UITheme",
    "SkinSet",
    "SkinAddDeathEffect",
    "SkinAddDeathEffectKing",
    "LoopingEffect",
    "EndConfetti1",
    "EndConfetti2",
    "ShowTrophies",
    "FixedArena",
    // Native-derived: 17.456.261209 MegaDraft natives (pool of Arena1..8, Arena_L) play as without it
    "FixedArenaPool",
];

pub const REWARDS: [&str; 6] = [
    "GoldPerTower1",
    "GoldPerTower2",
    "GoldPerTower3",
    "BattleRewardMode",
    "WinAwardBadge",
    "WinAwardBadge2",
];

pub const MATCHMAKING: [&str; 5] = [
    "ValidLadderMode",
    "ValidPartyMode",
    "ValidChallengeMode",
    "ValidFriendlyMode",
    "AllowBotPractice",
];

pub const DECK_LEGALITY: [&str; 6] = [
    "EventDeckSetLimit",
    "ForcedDeckCards",
    "ForcedDeckCardsUsingCardTheme",
    "DeckSpellSets",
    "AntiSpellSets",
    "EventDeckClanWar",
];

// Native-derived.
/// Columns the native battle leaves untouched: the timeline's own labels (its rates are the timeline
/// row's) and Crown Rush's extra crowns, which scale both sides' crowns alike.
pub const NATIVE_INERT: [&str; 6] = [
    "TripleElixir",
    "RampUpSpawnCount",
    "Overtime",
    "ExtraCrownsPerTower1",
    "ExtraCrownsPerTower2",
    "ExtraCrownsPerTower3",
];
// Crafted 16.635.8 1v1 reference battles: Triple/RampUp/Overtime_Ladder match with the
// label columns ignored; Ladder_CrownRush on 094341 and 052317 is byte-identical to Ladder. RampUpSpawnCount
// only counts with a mode spawn, which VERIFIED_MODE_SPAWNS gates.

/// `OUTSIDE_THE_BATTLE.contains(column)`; crsim adds NATIVE_INERT.
pub fn outside_the_battle(column: &str) -> bool {
    [&PRESENTATION[..], &REWARDS, &MATCHMAKING, &DECK_LEGALITY, &NATIVE_INERT]
        .iter()
        .any(|group| group.contains(&column))
}

pub const PLAYERS_DECKS: [&str; 2] = [COLLECTION, EVENT_DECK];

// Native-derived.
/// GlobalBuffs the battle plays (`BattleWorld::apply_global_buff`); any other still refuses.
pub const VERIFIED_GLOBAL_BUFFS: [&str; 1] = ["RageModeRage"];

// Native-derived.
/// Rows whose spawn columns the battle plays (`BattleWorld::start_mode_spawns`).
pub const VERIFIED_MODE_SPAWNS: [&str; 3] =
    ["RampUpElixirSpawnBanditMode_Ladder", "RampUpElixirSpawnRascals_Ladder", "RampUpElixirSpawnWBsMode_Ladder"];

// Native-derived.
/// Predefined-deck rows the battle plays: the replay's decks (the server's pick), the row's own
/// BattleStartCooldown, and MirrorDeck's in-order deal (`BattleRecords::game_mode_deals_in_order`).
pub const VERIFIED_PREDEFINED_DECKS: [&str; 2] = ["ClassicDecks_Friendly", "MirrorDeck_Friendly"];
const PREDEFINED_DECK_COLUMNS: [&str; 6] =
    [DECK_SELECTION, "PredefinedDecks", "SeparateTeamDecks", "BattleStartCooldown", MIRROR_DECK, "SameDeckOnBoth"];

// Native-derived.
/// Whether a row's deck selection is a draft the battle plays: the drafted decks, its ticks after
/// the draft phase, and the first step's re-deal (`replay_scenario::draft`, `ladder_match::draft`).
/// Its timeline is judged as any row's (e.g. DraftModeInsane on DoubleElixir).
pub fn verified_draft(mode: &GameRow) -> bool {
    mode.string(DECK_SELECTION).is_ok_and(|s| DRAFT_DECK_SELECTIONS.contains(&s.as_str()))
}

// Native-derived.
/// Whether a row's deck selection is a pick phase the battle plays (`replay_scenario::pick`): Pick with the
/// competitive pattern. Its timeline is judged as any row's.
pub fn verified_pick(mode: &GameRow) -> bool {
    mode.string(DECK_SELECTION).is_ok_and(|s| s == PICK_DECK_SELECTION) && mode.bool(PICK_PATTERN).unwrap_or(false)
}
const PICK_PATTERN: &str = "PickModeCompetitivePattern";
const PICK_COLUMNS: [&str; 3] = [DECK_SELECTION, "PickData", PICK_PATTERN];

// Native-derived.
/// Whether a row is a best-of match the battle plays (`replay::best_of_run`): BestOfGame with a deck pick a round.
pub fn verified_best_of(mode: &GameRow) -> bool {
    mode.bool(BEST_OF_GAME).unwrap_or(false)
        && mode.string(DECK_SELECTION).is_ok_and(|s| BEST_OF_DECK_SELECTIONS.contains(&s.as_str()))
}

// Native-derived.
/// Whether a row is Touchdown, which the battle plays (`ladder_match::touchdown`): its target and its draw rule.
pub fn verified_touchdown(mode: &GameRow) -> bool {
    mode.int_value(TARGET_TOUCHDOWNS).is_ok_and(|target| target != 0)
}
const TARGET_TOUCHDOWNS: &str = "TargetTouchdowns";
const TOUCHDOWN_COLUMNS: [&str; 2] = [TARGET_TOUCHDOWNS, "NoDraws"];

// Native-derived.
/// Whether a row is Heist, which the battle plays (`replay_scenario::heist`): a HeistStorage a side for towers.
pub fn verified_heist(mode: &GameRow) -> bool {
    mode.bool(HEIST).unwrap_or(false) && replaced_spawn_group(mode).is_ok_and(|group| group.as_deref() == Some(HEIST))
}
const HEIST: &str = "Heist";
const HEIST_COLUMNS: [&str; 2] = [HEIST, REPLACE_SPAWN_GROUPS];

// Native-derived.
/// Whether a row carries an Augment component, which the battle plays (`match::augment`); its config refuses
/// by name there.
pub fn verified_augment(mode: &GameRow) -> bool {
    let components = mode.value(COMPONENTS).filter(|c| c.is_array());
    components.is_some_and(|c| c.elements().any(|e| e.get("ClassType").is_some_and(|t| t.as_text() == "Augment")))
}
const COMPONENTS: &str = "Components";

fn verified_row_admits(mode: &GameRow, column: &str) -> bool {
    let name = mode.name();
    if (verified_touchdown(mode) && TOUCHDOWN_COLUMNS.contains(&column))
        || (verified_heist(mode) && HEIST_COLUMNS.contains(&column))
        || (verified_augment(mode) && column == COMPONENTS)
    {
        return true;
    }
    (VERIFIED_MODE_SPAWNS.contains(&name) && SPAWN_COLUMNS.contains(&column))
        || (VERIFIED_PREDEFINED_DECKS.contains(&name) && PREDEFINED_DECK_COLUMNS.contains(&column))
        || (verified_draft(mode) && column == DECK_SELECTION)
        || (verified_pick(mode) && PICK_COLUMNS.contains(&column))
        || (verified_best_of(mode) && (column == BEST_OF_GAME || column == DECK_SELECTION))
}

/// Each way `mode` differs from the Ladder row in a column the battle reads, as a refusal's
/// feature; empty for a row the Ladder match plays. The card level adjustment is the header rule's,
/// the forced opening card the deal's (`BattleRecords::mode_deck`), a verified GlobalBuff the
/// world's (`VERIFIED_GLOBAL_BUFFS`), and a verified row's spawn or deck columns (`verified_row_admits`).
/// crsim: `team_vs_team` (a 2v2 battle under a TvT row) admits the row's Players and the TeamVsTeam
/// timeline (`team_difference`).
pub fn battle_differences(tables: &GameTables, mode: &GameRow, team_vs_team: bool) -> Scenario<Vec<String>> {
    let ladder = tables.table(GAME_MODES)?.row(LADDER_GAME_MODE)?;
    let mut columns: BTreeSet<&str> = ladder.columns().keys().map(String::as_str).collect();
    columns.extend(mode.columns().keys().map(String::as_str));
    columns.retain(|column| !outside_the_battle(column));
    columns.remove(CARD_LEVEL_ADJUSTMENT);
    columns.remove(FORCED_CARD_IN_OPENING_HAND);
    let mut differences = Vec::new();
    for column in columns {
        if ladder.value(column) == mode.value(column) {
            continue;
        }
        if column == DECK_SELECTION && PLAYERS_DECKS.contains(&mode.string(column)?.as_str()) {
            continue;
        }
        if column == GLOBAL_BUFF && VERIFIED_GLOBAL_BUFFS.contains(&mode.string(column)?.as_str()) {
            continue;
        }
        // The match deals such a deck in order (`BattleRecords::game_mode_deals_in_order`).
        if column == FIXED_DECK_ORDER {
            continue;
        }
        if verified_row_admits(mode, column) {
            continue;
        }
        if team_vs_team && team_admits(tables, mode, column, &ladder.string(BATTLE_TIMELINE)?)? {
            continue;
        }
        if column == BATTLE_TIMELINE {
            if let Some(difference) = timeline_difference(tables, mode, &ladder.string(column)?)? {
                differences.push(difference);
            }
            continue;
        }
        differences.push(format!(
            "the game mode {}, whose {column} differs from the {LADDER_GAME_MODE} row's",
            mode.name()
        ));
    }
    Ok(differences)
}

/// A refusal for a mode whose timeline row differs from the Ladder row's timeline in any column
/// but its name; none when they are equal, as the match reads the mode's own timeline.
fn timeline_difference(
    tables: &GameTables,
    mode: &GameRow,
    ladder_timeline: &str,
) -> Scenario<Option<String>> {
    let timeline = mode.string(BATTLE_TIMELINE)?;
    let own = timeline_columns(tables, &timeline)?;
    let ladder = timeline_columns(tables, ladder_timeline)?;
    let mut columns: BTreeSet<&str> = own.keys().copied().collect();
    columns.extend(ladder.keys().copied());
    fn node<'v>(columns: &BTreeMap<&str, &'v Value>, column: &str) -> Option<JNode<'v>> {
        columns.get(column).copied().map(JNode::new)
    }
    columns.retain(|column| node(&own, column) != node(&ladder, column));
    if columns.is_empty() || plain_timeline(&own) {
        return Ok(None);
    }
    let listed: Vec<&str> = columns.into_iter().collect();
    Ok(Some(format!(
        "the game mode {} on the battle timeline {timeline}, which differs from the \
         {LADDER_GAME_MODE} row's {ladder_timeline} in {}; it needs a native recording of a \
         {timeline} battle (its elixir rates, overtime and tiebreaker are not established)",
        mode.name(),
        listed.join(", ")
    )))
}

// Native-derived.
/// A timeline the generic Timeline plays as the native battle does: Normal/Overtime sections, no
/// section flags, and no events but sounds. The others (BonusTime, ActionSummoners) still refuse.
fn plain_timeline(columns: &BTreeMap<&str, &Value>) -> bool {
    // F3 (crafted 16.635.8 references, 055326 as Double/Triple/7x/RampUp/Overtime_Ladder; 094341 as
    // Overtime_Ladder ends on the first crown @2861): every one matches byte for byte.
    let strings = |column: &str| -> Vec<String> {
        columns.get(column).and_then(|v| v.as_array()).map_or_else(Vec::new, |a| {
            a.iter().map(|x| x.as_str().unwrap_or("?").to_owned()).collect()
        })
    };
    strings("EventType").iter().all(|e| e == "PlaySound")
        && strings("SectionType").iter().all(|s| s == "Normal" || s == "Overtime")
        && strings("SectionFlags").iter().all(String::is_empty)
}

// Native-derived.
/// A 2v2 row's own columns: Players TvT, and the TeamVsTeam timeline, which differs from Ladder's
/// only in ElixirFullBarMS (the match reads it: 20261128-123411 gains 125 a tick, 40000 ms a bar).
fn team_admits(tables: &GameTables, mode: &GameRow, column: &str, ladder_timeline: &str) -> Scenario<bool> {
    if column == TEAM_PLAYERS_COLUMN {
        return Ok(mode.string(column)? == TEAM_VS_TEAM);
    }
    if column != BATTLE_TIMELINE || mode.string(column)? != TEAM_TIMELINE {
        return Ok(false);
    }
    let own = timeline_columns(tables, TEAM_TIMELINE)?;
    let ladder = timeline_columns(tables, ladder_timeline)?;
    let mut columns: BTreeSet<&str> = own.keys().copied().collect();
    columns.extend(ladder.keys().copied());
    Ok(columns.into_iter().all(|c| c == "ElixirFullBarMS" || column_node(&own, c) == column_node(&ladder, c)))
}

fn column_node<'v>(columns: &BTreeMap<&str, &'v Value>, column: &str) -> Option<JNode<'v>> {
    columns.get(column).copied().map(JNode::new)
}

const TEAM_PLAYERS_COLUMN: &str = "Players";
const TEAM_TIMELINE: &str = "TeamVsTeam";

fn timeline_columns<'t>(tables: &'t GameTables, timeline: &str) -> Scenario<BTreeMap<&'t str, &'t Value>> {
    let mut columns: BTreeMap<&str, &Value> = tables
        .table(BATTLE_TIMELINES)?
        .row(timeline)?
        .columns()
        .iter()
        .map(|(k, v)| (k.as_str(), v))
        .collect();
    columns.remove("Name");
    Ok(columns)
}
