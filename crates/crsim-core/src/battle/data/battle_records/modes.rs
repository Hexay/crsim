//! The facade's own readers: a game mode's timeline, start cooldown (and its 2v2 candidate) and
//! players, its deal order and spawns, the end screen delay and the globals.

use std::collections::BTreeSet;

use crsim_tables::battle::data::game_row::GameRow;

use super::BattleRecords;
use crate::battle::data::failure::{Built, check_argument};
use crate::battle::data::row_reader::{array_of, ints};
use crate::battle::r#match::battle_timeline::BattleTimeline;
use crate::battle::r#match::match_card::MatchCard;

const GAME_MODES: &str = "game_modes";
pub const FORCED_CARD_IN_OPENING_HAND: &str = "ForcedCardInOpeningHand";
pub const GLOBAL_BUFF: &str = "GlobalBuff";
pub const MIRROR_DECK: &str = "MirrorDeck";
pub const FIXED_DECK_ORDER: &str = "FixedDeckOrder";
/// The deck selections whose battle follows a draft of pick commands.
pub const DRAFT_DECK_SELECTIONS: [&str; 2] = ["Draft", "DraftCompetitive"];
/// The deck selection whose battle follows a pick phase from a drawn pool (PickMode, "Mega Draft").
pub const PICK_DECK_SELECTION: &str = "Pick";
pub const BEST_OF_GAME: &str = "BestOfGame";
/// The deck selections a best-of match picks a round's deck by (its side's decks are the replay's).
pub const BEST_OF_DECK_SELECTIONS: [&str; 2] = ["WarDeckPick", "QuadDeckPick"];
/// Each draft deck selection's picks per side: a Draft pick hands the card not taken to the opponent.
const DRAFT_PICKS: [i32; 2] = [4, 8];
/// The Draft selection's draft time, which no table holds (DraftCompetitive's is a global).
const DRAFT_TIME_S: i32 = 30;
const COMPETITIVE_DRAFT_TIME: &str = "COMPETITIVE_DRAFT_TIME";
const DRAFT_PICK_GRACE_MS: &str = "DRAFT_PICK_GRACE_MS";
const TICK_MS: i32 = 50;

/// A drafting row's picks per side and the tick of its deadline, its draft time plus the pick grace.
#[derive(Clone, Copy, Debug)]
pub struct DraftRules {
    pub picks: i32,
    pub deadline: i32,
    /// DraftCompetitive (three choices a pick, the offers drawn with seed retries), not Draft.
    pub competitive: bool,
}
/// A game mode's spawn columns, all read by `game_mode_spawn`.
pub const SPAWN_COLUMNS: [&str; 6] = [
    "SpawnCharacter",
    "SpawnCharacterCount",
    "SpawnCharacterInterval",
    "SpawnCharacterStartDelay",
    "SpawnCharacterSameSide",
    "RampUpSpawnCount",
];
const BATTLE_TIMELINES: &str = "battle_timelines";
const GLOBALS: &str = "globals";
const LOCATIONS: &str = "locations";
const WIN_CONDITION: &str = "WinCondition";
const NORMAL_WIN_CONDITION: &str = "Normal";

/// A game mode's spawn columns (`BattleRecords::game_mode_spawn`).
#[derive(Clone, Debug)]
pub struct ModeSpawnRow {
    pub character: String,
    pub count: i32,
    pub interval_ms: i32,
    pub start_delay_ms: i32,
    pub same_side: bool,
    pub ramp_up: bool,
}

/// The section types of a battle timeline by name; the order is their number.
const SECTION_TYPES: [&str; 3] = ["Normal", "Overtime", "BonusTime"];

impl BattleRecords {
    fn game_mode_row(&self, game_mode: &str) -> Built<&GameRow> {
        let modes = self.tables().table(GAME_MODES)?;
        check_argument(modes.has(game_mode), || {
            format!("the game tables have no game mode {game_mode}")
        })?;
        Ok(modes.row(game_mode)?)
    }

    fn global_row(&self, name: &str) -> Built<&GameRow> {
        let globals = self.tables().table(GLOBALS)?;
        check_argument(globals.has(name), || format!("the game tables have no global {name}"))?;
        Ok(globals.row(name)?)
    }

    /// The battle timeline of a game mode: its row's BattleTimeline, read from the battle
    /// timelines table. Each array column is as long as the row gives it.
    pub fn game_mode_timeline(&self, game_mode: &str) -> Built<BattleTimeline> {
        let name = self.game_mode_row(game_mode)?.string("BattleTimeline")?;
        let timelines = self.tables().table(BATTLE_TIMELINES)?;
        check_argument(timelines.has(&name), || {
            format!("the game tables have no battle timeline {name}")
        })?;
        let row = timelines.row(&name)?;
        let mut types = Vec::new();
        for kind in row.strings("SectionType")? {
            let number = SECTION_TYPES.iter().position(|t| *t == kind);
            check_argument(number.is_some(), || format!("{name} has a section of type {kind}"))?;
            types.push(number.expect("checked") as i32);
        }
        let mut notify = Vec::new();
        for element in array_of(row, "ElixirNotifyChange")? {
            notify.push(row.bool_element("ElixirNotifyChange", element)?);
        }
        Ok(BattleTimeline {
            name: row.name().to_owned(),
            starting_elixir: row.int_value("StartingElixir")?,
            section_lengths: ints(row, "SectionLength")?,
            section_types: types,
            section_flags: ints(row, "SectionFlags")?,
            rate_lengths: ints(row, "ElixirRateLength")?,
            full_bar_ms: ints(row, "ElixirFullBarMS")?,
            rate_visible: ints(row, "ElixirRateVisible")?,
            rate_notify: notify,
            cooldown_lengths: ints(row, "NextSpellCooldownLength")?,
            cooldown_ms: ints(row, "NextSpellCooldownMS")?,
            event_times: ints(row, "EventTime")?,
        })
    }

    /// A game mode's start cooldown in milliseconds: the row's BattleStartCooldown, or, where the
    /// row leaves it empty, the global LOGIC_BATTLE_START_COOLDOWN.
    pub fn battle_start_cooldown_ms(&self, game_mode: &str) -> Built<i32> {
        let own = self.game_mode_row(game_mode)?.int_value("BattleStartCooldown")?;
        if own != 0 { Ok(own) } else { self.global_number("LOGIC_BATTLE_START_COOLDOWN") }
    }

    // Native-derived.
    /// The 2v2 candidate for a game mode's start cooldown in milliseconds: the global
    /// LOGIC_BATTLE_START_COOLDOWN_2V2 where the row leaves BattleStartCooldown empty, else none
    /// (the row's own value is the only one). TvT plays it (R4, `LadderMatch::start_cooldown_ticks`).
    pub fn battle_start_cooldown_2v2_ms(&self, game_mode: &str) -> Built<Option<i32>> {
        let own = self.game_mode_row(game_mode)?.int_value("BattleStartCooldown")?;
        if own != 0 { Ok(None) } else { Ok(Some(self.global_number("LOGIC_BATTLE_START_COOLDOWN_2V2")?)) }
    }

    // Native-derived.
    /// A deck as a game mode deals it: the named match cards, with the card its
    /// ForcedCardInOpeningHand names forced into the opening hand.
    pub fn mode_deck(&self, game_mode: &str, names: &[String]) -> Built<Vec<MatchCard>> {
        let forced = self.game_mode_row(game_mode)?.string(FORCED_CARD_IN_OPENING_HAND)?;
        let mut deck = Vec::new();
        for name in names {
            if name.is_empty() {
                deck.push(MatchCard::empty_slot());
                continue;
            }
            let mut card = (*self.match_card(name)?).clone();
            // F4 (crafted 091349, 055326 as EventDeck_Void_Launch): both hands open with DarkMagic @0.
            card.force_to_starting_hand |= card.name == forced;
            deck.push(card);
        }
        Ok(deck)
    }

    // Native-derived.
    /// A game mode's GlobalBuff column: the buff every character and tower carries, or empty.
    pub fn game_mode_global_buff(&self, game_mode: &str) -> Built<String> {
        Ok(self.game_mode_row(game_mode)?.string(GLOBAL_BUFF)?)
    }

    // Native-derived.
    /// Whether a game mode deals each deck in its own order with no shuffle draw (its MirrorDeck or
    /// FixedDeckOrder; craft FDC 20261203-142802).
    pub fn game_mode_deals_in_order(&self, game_mode: &str) -> Built<bool> {
        let row = self.game_mode_row(game_mode)?;
        Ok(row.bool(MIRROR_DECK)? || row.bool(FIXED_DECK_ORDER)?)
    }

    // Native-derived.
    /// Whether a game mode's battle follows a draft (its DeckSelection is one of DRAFT_DECK_SELECTIONS).
    pub fn game_mode_drafts(&self, game_mode: &str) -> Built<bool> {
        let selection = self.game_mode_row(game_mode)?.string("DeckSelection")?;
        Ok(DRAFT_DECK_SELECTIONS.contains(&selection.as_str()) || selection == PICK_DECK_SELECTION)
    }

    // Native-derived.
    /// Whether a game mode plays a best-of match of rounds (its BestOfGame), each side picking one of its decks a round.
    pub fn game_mode_best_of(&self, game_mode: &str) -> Built<bool> {
        Ok(self.game_mode_row(game_mode)?.bool(BEST_OF_GAME)?)
    }

    // Native-derived.
    /// A game mode's TargetTouchdowns: 0 but for Touchdown (`ladder_match::touchdown`).
    pub fn game_mode_target_touchdowns(&self, game_mode: &str) -> Built<i32> {
        Ok(self.game_mode_row(game_mode)?.int_value("TargetTouchdowns")?)
    }

    // Native-derived.
    /// Whether a game mode's draft is a pick phase (`replay_scenario::pick`), not offers.
    pub fn game_mode_picks(&self, game_mode: &str) -> Built<bool> {
        Ok(self.game_mode_row(game_mode)?.string("DeckSelection")? == PICK_DECK_SELECTION)
    }

    // Native-derived.
    /// A drafting game mode's picks per side and deadline; none for a row that doesn't draft.
    pub fn game_mode_draft_rules(&self, game_mode: &str) -> Built<Option<DraftRules>> {
        let selection = self.game_mode_row(game_mode)?.string("DeckSelection")?;
        let Some(at) = DRAFT_DECK_SELECTIONS.iter().position(|s| *s == selection) else {
            return Ok(None);
        };
        let seconds = if at == 0 { DRAFT_TIME_S } else { self.global_number(COMPETITIVE_DRAFT_TIME)? };
        let grace_ms = self.global_number(DRAFT_PICK_GRACE_MS)?;
        Ok(Some(DraftRules { picks: DRAFT_PICKS[at], deadline: (seconds * 1000 + grace_ms) / TICK_MS, competitive: at == 1 }))
    }

    // Native-derived.
    /// A game mode's character spawn, none when its SpawnCharacter is empty.
    pub fn game_mode_spawn(&self, game_mode: &str) -> Built<Option<ModeSpawnRow>> {
        let row = self.game_mode_row(game_mode)?;
        let [character, count, interval, delay, same_side, ramp_up] = SPAWN_COLUMNS;
        let character = row.string(character)?;
        if character.is_empty() {
            return Ok(None);
        }
        Ok(Some(ModeSpawnRow {
            character,
            count: row.int_value(count)?,
            interval_ms: row.int_value(interval)?,
            start_delay_ms: row.int_value(delay)?,
            same_side: row.bool(same_side)?,
            ramp_up: row.bool(ramp_up)?,
        }))
    }

    // Native-derived.
    /// A game mode's Players column: `PvP`, `TvT` (2v2), ...
    pub fn game_mode_players(&self, game_mode: &str) -> Built<String> {
        Ok(self.game_mode_row(game_mode)?.string("Players")?)
    }

    /// The end screen's delay, in milliseconds: every location's, refused if they differ.
    pub fn end_screen_delay_ms(&self) -> Built<i32> {
        self.decoded.end_screen_delay_ms.get_or_init(|| self.decode_end_screen_delay_ms()).clone()
    }

    fn decode_end_screen_delay_ms(&self) -> Built<i32> {
        let mut delays = BTreeSet::new();
        for row in self.tables().table(LOCATIONS)?.rows() {
            delays.insert(row.int_value("EndScreenDelay")?);
        }
        check_argument(delays.len() == 1, || {
            let listed: Vec<String> = delays.iter().map(i32::to_string).collect();
            format!("the locations' end screen delays differ: [{}]", listed.join(", "))
        })?;
        Ok(*delays.first().expect("one delay"))
    }

    /// Refuses tables whose locations set a win condition other than `Normal`, the one
    /// crsim plays (every location sets it in 16.635.8 and 17.456.261206).
    pub fn check_win_conditions(&self) -> Built<()> {
        self.decoded.win_conditions.get_or_init(|| self.decode_win_conditions()).clone()
    }

    fn decode_win_conditions(&self) -> Built<()> {
        for row in self.tables().table(LOCATIONS)?.rows() {
            let condition = row.string(WIN_CONDITION)?;
            check_argument(condition == NORMAL_WIN_CONDITION, || {
                format!("the location {} sets the win condition {condition}, which crsim does not play", row.name())
            })?;
        }
        Ok(())
    }

    /// A published global's number.
    pub fn global_number(&self, name: &str) -> Built<i32> {
        Ok(self.global_row(name)?.int_value("NumberValue")?)
    }

    /// A published global's flag.
    pub fn global_boolean(&self, name: &str) -> Built<bool> {
        Ok(self.global_row(name)?.bool("BooleanValue")?)
    }

    /// A published global's text.
    pub fn global_text(&self, name: &str) -> Built<String> {
        Ok(self.global_row(name)?.string("TextValue")?)
    }
}
