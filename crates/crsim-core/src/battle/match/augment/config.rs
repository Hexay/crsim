// Native-derived.
//! A game mode's Augment component and the rows it reads (AUGMENT, AUGMENT_WAVE). Only the config the
//! MegaDraft rows set is played; any other value of a column the battle reads refuses by name.

use serde_json::{Map, Value};

use crate::battle::data::battle_records::BattleRecords;
use crate::battle::data::failure::{Built, Failure};

const GAME_MODES: &str = "game_modes";
const COMPONENTS: &str = "Components";
const CLASS_TYPE: &str = "ClassType";
const AUGMENT: &str = "Augment";
const AUGMENTS: &str = "augments";
const WAVES: &str = "augment_waves";
const BUFFS: &str = "character_buffs";
const TICK_MS: i32 = 50;
/// libg 0xff812c: the pause a wave opens is the selection limit plus the after-pause plus 1500 ms.
const PAUSE_EXTRA_MS: i32 = 1500;
/// libg 0xff7adc: an offer's timer is the selection limit plus 30 steps.
const TIMER_EXTRA: i32 = 30;
/// Components the battle never reads (music).
const PRESENTATION_COMPONENTS: [&str; 1] = ["BattleMusic"];
/// Augment columns with no battle effect: names, UI effects and the UI-only minimum (0xff7064).
const UI_KEYS: [&str; 4] = ["Name", CLASS_TYPE, "CardEffectsByRarity", "MinRequiredTicksToShowAugmentSelection"];
/// The columns `config` reads into the played config.
const READ_KEYS: [&str; 6] = [
    "WaveData",
    "WaveSelectionTimeLimitS",
    "PauseAfterAugmentSelectionMS",
    "InitialBuffKingTowner",
    "InitialBuffPrincessTowner",
    "SkipSelectionMaxWaves",
];
/// The draw and skip switches `Draw` plays either way (absent = off).
const SAME_VARIETY: &str = "SameVarietySelection";
const FLOOR: &str = "RarityFloorEnabled";
const CEILING: &str = "RarityCeilingEnabled";
const SKIP: &str = "SkipSelectionEnabled";
const SWITCHES: [&str; 4] = [SAME_VARIETY, FLOOR, CEILING, SKIP];
/// The played config's columns and the values it is played with; absent counts as the ctor default.
const PINNED: [(&str, bool); 6] = [
    ("DraftIncludesFirstAugment", false),
    ("DisableTowerDeathCompensation", true),
    ("PauseGameOnAugmentSelection", true),
    ("ResolveOnAllSelected", false),
    ("AllowMultipleAugmentsPerCard", false),
    ("LegendaryDraftEnabled", false),
];
const DEFAULT_CANDIDATES: i64 = 2;
/// The rarity of an AUGMENT row, as the draw indexes wave weights (Common 0 .. Global 3); others never match.
const RARITIES: [&str; 4] = ["Rarity_Common", "Rarity_Rare", "Rarity_Epic", "Rarity_Global"];
const WEIGHTS: [&str; 4] = ["CommonWeight", "RareWeight", "EpicWeight", "GlobalWeight"];
/// AUGMENT columns that act in the battle besides the card swap; a poolable row setting one refuses.
const ACTING_COLUMNS: [&str; 3] = ["CharacterBuff", "BuildingBuff", "RegenRate"];

#[derive(Clone, Debug)]
pub struct Wave {
    pub start_ticks: i32,
    pub weights: [i32; 4],
    pub allow_previously_shown: bool,
}

#[derive(Clone, Debug)]
pub struct AugmentRow {
    pub name: String,
    /// 0..3 as `RARITIES`; 4 for any other (a legendary upgrade), which no draw matches.
    pub rarity: usize,
    pub weight: i32,
    pub old_spell: Option<String>,
    pub new_spell: String,
}

#[derive(Clone, Debug)]
pub struct AugmentConfig {
    pub waves: Vec<Wave>,
    /// The AUGMENT table in table order, the order a pool keeps.
    pub rows: Vec<AugmentRow>,
    pub candidates: usize,
    pub timer: i32,
    pub pause: i32,
    pub pause_after: i32,
    /// InitialBuffKingTowner / InitialBuffPrincessTowner as the tower hit point percent they set (`tower_percent`).
    pub king_percent: i32,
    pub princess_percent: i32,
    pub draw: Draw,
}

/// The rarity draw's and the skip's switches (cfg +0xb0, +0xb1, +0xb2, +0xc2/+0xc4).
#[derive(Clone, Debug, Default)]
pub struct Draw {
    /// One rarity draw serves every slot (0xff812c).
    pub same_variety: bool,
    /// Waves never draw below the highest rarity offered so far (AC+0x20).
    pub floor: bool,
    /// With the floor: no rarity above one past the floor, at most Global.
    pub ceiling: bool,
    /// The waves (from the first) whose offer can be skipped; 0 when skipping is off.
    pub skip_waves: usize,
}

/// The mode's Augment component, none for a mode without one.
pub fn config(records: &BattleRecords, game_mode: &str) -> Built<Option<AugmentConfig>> {
    let tables = records.tables();
    let row = tables.table(GAME_MODES)?.row(game_mode)?;
    let Some(Value::Array(components)) = row.columns().get(COMPONENTS) else {
        return Ok(None);
    };
    let mut augment = None;
    for component in components {
        let class = component.get(CLASS_TYPE).and_then(Value::as_str).unwrap_or_default();
        if class == AUGMENT && augment.is_none() {
            augment = component.as_object();
        } else if !PRESENTATION_COMPONENTS.contains(&class) {
            return Err(refuse(game_mode, format!("a {class} component")));
        }
    }
    let Some(augment) = augment else { return Ok(None) };
    check_keys(game_mode, augment)?;
    let int = |key: &str| augment.get(key).and_then(Value::as_i64).map(|v| v as i32);
    let text = |key: &str| augment.get(key).and_then(Value::as_str).unwrap_or_default().to_owned();
    let limit_s = int("WaveSelectionTimeLimitS").unwrap_or(5);
    let after_ms = int("PauseAfterAugmentSelectionMS").unwrap_or(0);
    let wave_names: Vec<&str> =
        augment.get("WaveData").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect();
    let waves = wave_names.iter().map(|name| wave(records, name)).collect::<Built<Vec<_>>>()?;
    let on = |key: &str| augment.get(key).and_then(Value::as_bool).unwrap_or(false);
    let draw = Draw {
        same_variety: on(SAME_VARIETY),
        floor: on(FLOOR),
        ceiling: on(CEILING),
        skip_waves: if on(SKIP) { int("SkipSelectionMaxWaves").unwrap_or(0).max(0) as usize } else { 0 },
    };
    Ok(Some(AugmentConfig {
        waves,
        rows: rows(records, game_mode)?,
        candidates: DEFAULT_CANDIDATES as usize,
        timer: limit_s * 1000 / TICK_MS + TIMER_EXTRA,
        pause: (after_ms + limit_s * 1000 + PAUSE_EXTRA_MS) / TICK_MS,
        pause_after: after_ms / TICK_MS,
        king_percent: tower_percent(records, game_mode, &text("InitialBuffKingTowner"))?,
        princess_percent: tower_percent(records, game_mode, &text("InitialBuffPrincessTowner"))?,
        draw,
    }))
}

// Native 20261203-071751 (md2): every tower's hp and max double from the first step (4824 -> 9648, 3052 -> 6104).
/// A tower buff the battle plays: a permanent buff (libg 0xffdde4, 999999999 ms) setting HitpointMultiplier alone,
/// as the percent the tower's hit points and maximum take; 100 for none. Any other column refuses.
fn tower_percent(records: &BattleRecords, game_mode: &str, buff: &str) -> Built<i32> {
    if buff.is_empty() {
        return Ok(100);
    }
    let row = records.tables().table(BUFFS)?.row(buff)?;
    let other = row.set_columns().into_iter().find(|c| !["HitpointMultiplier", "Rarity"].contains(&c.as_str()));
    if let Some(column) = other {
        return Err(refuse(game_mode, format!("the tower buff {buff} setting {column}")));
    }
    Ok(row.int_value("HitpointMultiplier")?)
}

fn check_keys(game_mode: &str, augment: &Map<String, Value>) -> Built<()> {
    for (key, value) in augment {
        let key = key.as_str();
        let read = UI_KEYS.contains(&key) || READ_KEYS.contains(&key);
        let candidates = key == "CandidateCountPerWave" && value.as_i64() == Some(DEFAULT_CANDIDATES);
        if SWITCHES.contains(&key) {
            if !value.is_boolean() {
                return Err(refuse(game_mode, format!("{key} {value}")));
            }
            continue;
        }
        match PINNED.iter().find(|(k, _)| *k == key) {
            Some((_, played)) if value.as_bool() != Some(*played) => {
                return Err(refuse(game_mode, format!("{key} {value}")));
            }
            None if !read && !candidates => return Err(refuse(game_mode, format!("the column {key}"))),
            _ => {}
        }
    }
    let defaults_on = PINNED.iter().filter(|(k, played)| *played && !augment.contains_key(*k));
    if let Some((key, _)) = defaults_on.into_iter().next() {
        return Err(refuse(game_mode, format!("{key} left at its default")));
    }
    Ok(())
}

fn wave(records: &BattleRecords, name: &str) -> Built<Wave> {
    let row = records.tables().table(WAVES)?.row(name)?;
    let mut weights = [0; 4];
    for (weight, column) in weights.iter_mut().zip(WEIGHTS) {
        *weight = row.int_value(column)?;
    }
    Ok(Wave {
        start_ticks: row.int_value("StartTimeS")? * 1000 / TICK_MS,
        weights,
        allow_previously_shown: row.bool("AllowPreviouslyShownAugments")?,
    })
}

fn rows(records: &BattleRecords, game_mode: &str) -> Built<Vec<AugmentRow>> {
    let mut out = Vec::new();
    let table = records.tables().table(AUGMENTS)?;
    let mut ordered: Vec<_> = table.rows().collect();
    ordered.sort_by_key(|row| row.index());
    for row in ordered {
        let named = row.string("Rarity")?;
        let rarity = RARITIES.iter().position(|r| *r == named).unwrap_or(RARITIES.len());
        if rarity < RARITIES.len()
            && let Some(column) = ACTING_COLUMNS.iter().find(|c| row.value(c).is_some())
        {
            return Err(refuse(game_mode, format!("the augment {} setting {column}", row.name())));
        }
        let old = row.string("OldSpell")?;
        out.push(AugmentRow {
            name: row.name().to_owned(),
            rarity,
            weight: row.int_value("Weight")?,
            old_spell: (!old.is_empty()).then_some(old),
            new_spell: row.string("NewSpell")?,
        });
    }
    Ok(out)
}

fn refuse(game_mode: &str, what: String) -> Failure {
    Failure::unsupported(format!(
        "the game mode {game_mode}'s Augment component with {what}, which no native recording establishes"
    ))
}
