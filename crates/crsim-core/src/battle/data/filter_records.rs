//! The game object filters of the battle, built from the game object filters table.

use std::collections::{BTreeSet, HashSet};

use crsim_tables::battle::data::game_row::GameRow;
use crsim_tables::battle::data::game_table::GameTable;
use crsim_tables::battle::data::game_tables::GameTables;

use super::client_17_456;
use super::failure::{Built, Failure};
use super::row_reader::{sets, tag_bits};
use crate::battle::filter::game_object_filter::GameObjectFilter;

const GAME_OBJECT_FILTERS: &str = "game_object_filters";

const PRESENTATION_FILTER_COLUMNS: [&str; 1] = ["FilterDescriptionTID"];

// Gotcha: 17.456 libg has no MatchBuildings string; its loader 0x1117720 reads MatchTypeBuildings only.
const INERT_FILTER_COLUMNS_17456: [&str; 1] = ["MatchBuildings"];

/// Each kind a Filters list may name, with the switch column of the same test.
const FILTER_LIST_SWITCHES: [(&str, &str); 16] = [
    ("Hidden", "FilterHidden"),
    ("Invisible", "FilterInvisible"),
    ("Underground", "FilterUnderground"),
    ("Buildings", "FilterBuildings"),
    ("Towers", "FilterTowers"),
    ("Summoner", "FilterSummoner"),
    ("Flying", "FilterFlying"),
    ("Jumping", "FilterJumping"),
    ("DashImmune", "FilterDashImmune"),
    ("Dragging", "FilterDragging"),
    ("Cloning", "FilterCloning"),
    ("NoHitpointComponent", "FilterIfNoHitpointComponent"),
    ("PushbackIgnore", "FilterPushbackIgnore"),
    ("SameObjects", "FilterSameObjects"),
    ("PrincessTowers", "FilterPrincessTowers"),
    ("Clones", "FilterClones"),
];

/// The kinds a Filters list may name that no switch tests.
const LIST_ONLY_FILTER_KINDS: [&str; 3] = ["Self", "Kamikaze", "IgnoreResurrect"];

#[derive(Debug, Default)]
pub struct FilterRecords {}

impl FilterRecords {
    pub fn new() -> Self {
        FilterRecords::default()
    }

    pub fn filter(&self, tables: &GameTables, name: &str) -> Built<GameObjectFilter> {
        let table = tables.table(GAME_OBJECT_FILTERS)?;
        if !table.has(name) {
            return Err(Failure::unsupported(format!(
                "the game object filter {name}, which the game tables do not hold"
            )));
        }
        let row = table.row(name)?.tracking();
        let filter = filter_of(tables, &row)?;
        let base_resolved = base_resolved(table, &row)?;
        let client_17_456 = client_17_456::plays(tables.version());
        let mut unread = Vec::new();
        for column in row.columns().keys() {
            let c = column.as_str();
            if !row.read().contains(c)
                && !PRESENTATION_FILTER_COLUMNS.contains(&c)
                && !(client_17_456 && INERT_FILTER_COLUMNS_17456.contains(&c))
                && !(c == "Base" && base_resolved)
                && sets(&row, c)
            {
                unread.push(column.clone());
            }
        }
        if !unread.is_empty() {
            unread.sort();
            return Err(Failure::unsupported(format!(
                "the game object filter {name} sets columns not modelled: [{}]",
                unread.join(", ")
            )));
        }
        Ok(filter)
    }
}

/// Whether a Base written "FILTER.name" names a row of this table whose every column the row
/// sets to the same value.
fn base_resolved(table: &GameTable, row: &GameRow) -> Built<bool> {
    // Read from the raw columns, so that a Base not resolved stays unread and is refused.
    let Some(serde_json::Value::String(value)) = row.columns().get("Base") else {
        return Ok(false);
    };
    let Some(base_name) = value.strip_prefix("FILTER.") else {
        return Ok(false);
    };
    if !table.has(base_name) {
        return Ok(false);
    }
    for (key, value) in table.row(base_name)?.columns() {
        if row.columns().get(key) != Some(value) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The switch's own column, or for a row with a Filters list, the list naming its kind.
fn filter_switch(row: &GameRow, listed: Option<&HashSet<String>>, column: &str) -> Built<bool> {
    let Some(listed) = listed else {
        return Ok(row.bool(column)?);
    };
    if row.bool(column)? {
        return Err(Failure::unsupported(format!(
            "the game object filter {} writes both a Filters list and the switch {column}, which \
             no data version writes together",
            row.name()
        )));
    }
    let kind = FILTER_LIST_SWITCHES
        .iter()
        .find(|(_, switch)| *switch == column)
        .map(|(kind, _)| *kind);
    Ok(kind.is_some_and(|k| listed.contains(k)))
}

fn filter_list_only(listed: Option<&HashSet<String>>, kind: &str) -> bool {
    listed.is_some_and(|l| l.contains(kind))
}

/// The kinds a Filters list names, or None for a row without it; a single text is a list of one.
fn listed_kinds(row: &GameRow) -> Built<Option<HashSet<String>>> {
    if !row.has("Filters") {
        return Ok(None);
    }
    let kinds = if row.value("Filters").is_some_and(|v| v.is_textual()) {
        vec![row.string("Filters")?]
    } else {
        row.strings("Filters")?
    };
    let mut listed = HashSet::new();
    for kind in kinds {
        if !FILTER_LIST_SWITCHES.iter().any(|(k, _)| *k == kind)
            && !LIST_ONLY_FILTER_KINDS.contains(&kind.as_str())
        {
            return Err(Failure::unsupported(format!(
                "the game object filter {} lists the kind {kind} in Filters, which is not modelled",
                row.name()
            )));
        }
        listed.insert(kind);
    }
    Ok(Some(listed))
}

fn string_set(row: &GameRow, column: &str) -> Built<BTreeSet<String>> {
    Ok(row.strings(column)?.into_iter().collect())
}

/// 17.456 writes 16.635's FilterIfNotBuffedByChecker as FilterIfNotBuffed with
/// FilterIfNotBuffedConditions [CreatedByChecker] (all three rows); other conditions refuse.
fn required_buffs_from_asker(row: &GameRow) -> Built<BTreeSet<String>> {
    let mut buffs = string_set(row, "FilterIfNotBuffedByChecker")?;
    let split = string_set(row, "FilterIfNotBuffed")?;
    let conditions = string_set(row, "FilterIfNotBuffedConditions")?;
    if split.is_empty() && conditions.is_empty() {
        return Ok(buffs);
    }
    if split.is_empty() || conditions.iter().map(String::as_str).ne(["CreatedByChecker"]) {
        return Err(Failure::unsupported(format!(
            "the game object filter {} sets FilterIfNotBuffed {split:?} with conditions {conditions:?}, not modelled",
            row.name()
        )));
    }
    buffs.extend(split);
    Ok(buffs)
}

fn filter_of(tables: &GameTables, row: &GameRow) -> Built<GameObjectFilter> {
    let listed = listed_kinds(row)?;
    let l = listed.as_ref();
    let switch = |column: &str| filter_switch(row, l, column);
    Ok(GameObjectFilter {
        match_team_own: row.bool("MatchTeamOwn")?,
        match_team_enemy: row.bool("MatchTeamEnemy")?,
        match_type_characters: row.bool("MatchTypeCharacters")?,
        match_type_buildings: row.bool("MatchTypeBuildings")?,
        match_type_projectiles: row.bool("MatchTypeProjectiles")?,
        match_type_aoe: row.bool("MatchTypeAoe")?,
        match_type_goblin_ref: row.bool("MatchTypeGoblinRef")?,
        match_towers: row.bool("MatchTowers")?,
        filter_hidden: switch("FilterHidden")?,
        filter_invisible: switch("FilterInvisible")?,
        filter_underground: switch("FilterUnderground")?,
        filter_buildings: switch("FilterBuildings")?,
        filter_towers: switch("FilterTowers")?,
        filter_summoner: switch("FilterSummoner")?,
        filter_flying: switch("FilterFlying")?,
        filter_jumping: switch("FilterJumping")?,
        filter_dash_immune: switch("FilterDashImmune")?,
        filter_dragging: switch("FilterDragging")?,
        filter_cloning: switch("FilterCloning")?,
        filter_if_no_hitpoint_component: switch("FilterIfNoHitpointComponent")?,
        filter_pushback_ignore: switch("FilterPushbackIgnore")?,
        match_attached_children: row.bool("MatchAttachedChildren")?,
        filter_same_objects: switch("FilterSameObjects")?,
        filter_tags: tag_bits(tables, &row.string("FilterTags")?)?,
        filter_princess_towers: switch("FilterPrincessTowers")?,
        filter_dead: !row.has("FilterDead") || row.bool("FilterDead")?,
        // A row that leaves it out takes client 16.635.1's class default, on.
        respect_dodging_damage_cooldown: !row.has("RespectDodgingDamageCooldown")
            || row.bool("RespectDodgingDamageCooldown")?,
        filter_clones: switch("FilterClones")?,
        match_self: row.bool("MatchSelf")?,
        filter_self: filter_list_only(l, "Self"),
        filter_kamikaze: filter_list_only(l, "Kamikaze"),
        filter_ignore_resurrect: filter_list_only(l, "IgnoreResurrect"),
        include_characters_with_data: string_set(row, "IncludeCharactersWithData")?,
        exclude_characters_with_data: string_set(row, "ExcludeCharactersWithData")?,
        require_buffs_from_asker: required_buffs_from_asker(row)?,
        refuse_buffs_from_asker: string_set(row, "FilterIfBuffedByChecker")?,
    })
}
