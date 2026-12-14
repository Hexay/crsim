//! An NPC's deck: its predefined deck's cards and levels, and the towers it plays with.

use crsim_tables::JNode;
use crsim_tables::battle::data::game_row::GameRow;
use crsim_tables::battle::data::game_tables::GameTables;

use super::json_text::json_text;
use super::replay_scenario::{Mapping, RARITIES, Refusals, SUPPORT_RARITIES};
use super::scenario_error::Scenario;

pub const PREDEFINED_DECKS: &str = "predefined_decks";

pub const NPC_TOWERS: &str = "King_PrincessTowers";

const CARD_TABLES: [&str; 3] = ["spells_characters", "spells_buildings", "spells_other"];

// Iterated in declaration order; no result may depend on that order.
const UNSET: [&str; 6] = [
    "CardForm",
    "RandomSpellSets",
    "SupportCards",
    "SupportCardLevel",
    "NemesisDeck",
    "SupportAnySpellLevel",
];

const READ: [&str; 5] = ["Name", "Spells", "SpellLevel", "Description", "TID"];

/// `NpcDeck.Deck`: the NPC's side, cards and levels, and its towers' spawn group and level.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Deck {
    pub side: i32,
    pub cards: Vec<String>,
    pub levels: Vec<i32>,
    pub towers: String,
    pub tower_level: i32,
}

pub struct NpcDeck<'s> {
    tables: &'s GameTables,
    mapping: &'s mut Mapping,
    refuse: &'s mut Refusals,
}

impl<'s> NpcDeck<'s> {
    pub fn new(tables: &'s GameTables, mapping: &'s mut Mapping, refuse: &'s mut Refusals) -> Self {
        NpcDeck {
            tables,
            mapping,
            refuse,
        }
    }

    pub fn read(&mut self, deck: &GameRow, side: i32, written: JNode<'_>) -> Scenario<Option<Deck>> {
        let where_ = format!("{PREDEFINED_DECKS}.{}", deck.name());
        for column in deck.columns().keys() {
            if !READ.contains(&column.as_str()) && !UNSET.contains(&column.as_str()) {
                self.refuse.refuse(
                    format!("the predefined deck column {column}, which has no mapping"),
                    where_.clone(),
                )?;
            }
        }
        for column in UNSET {
            if set(deck, column) {
                self.refuse.refuse(
                    format!("the predefined deck column {column}, whose effect is not established"),
                    where_.clone(),
                )?;
            }
        }
        let spells = deck.strings("Spells")?;
        let spell_levels = deck.ints("SpellLevel")?;
        if spells.is_empty() || spells.len() != spell_levels.len() {
            self.refuse.refuse(
                "a predefined deck whose Spells and SpellLevel are not one each",
                where_,
            )?;
            return Ok(None);
        }
        let mut levels = vec![0; spells.len()];
        for i in 0..spells.len() {
            let Some(card) = self.card(&spells[i])? else {
                self.refuse.refuse(
                    "a predefined deck card that is no card row",
                    format!("{where_}.Spells={}", bracket_list(&spells)),
                )?;
                return Ok(None);
            };
            let rarity = self.tables.table(RARITIES)?.row(&card.string("Rarity")?)?;
            let level_index = spell_levels[i] - 1;
            if rarity.name() == "Champion" {
                self.refuse.refuse(
                    "a champion in an NPC's deck, whose king slots are not established",
                    where_.clone(),
                )?;
            }
            if level_index < 0 || level_index >= rarity.int_value("LevelCount")? {
                self.refuse.refuse(
                    "a predefined deck level outside its card's rarity",
                    format!("{where_}.SpellLevel={}", bracket_list(&spell_levels)),
                )?;
            }
            levels[i] = level_index + rarity.int_value("RelativeLevel")? + 1;
        }
        self.check_empty(written, side, spells.len())?;
        let towers = self.tables.table("support_cards")?.row(NPC_TOWERS)?;
        let tower_rarity = self
            .tables
            .table(SUPPORT_RARITIES)?
            .row(&towers.string("Rarity")?)?;
        self.mapping.insert(
            format!("{PREDEFINED_DECKS}.Spells/SpellLevel"),
            "consumed: the NPC's deck in order, card i at level index SpellLevel[i] less 1, plus \
             its rarity's RelativeLevel, plus 1"
                .to_owned(),
        );
        self.mapping.insert(
            format!("{PREDEFINED_DECKS}.Description/TID"),
            "carried: presentation".to_owned(),
        );
        Ok(Some(Deck {
            side,
            cards: spells,
            levels,
            towers: towers.string("SpawnGroup")?,
            tower_level: tower_rarity.int_value("RelativeLevel")? + 1,
        }))
    }

    fn check_empty(&mut self, deck: JNode<'_>, side: i32, cards: usize) -> Scenario<()> {
        let where_ = format!("battle.deck{side}");
        let entries = deck.path("sp");
        let mut empty = entries.is_array() && entries.size() == cards;
        for entry in entries.elements() {
            empty &= entry.is_object() && entry.is_empty();
        }
        if !empty {
            self.refuse.refuse(
                "an NPC deck the replay writes other than one empty entry per predefined card",
                format!("{where_}.sp={}", json_text(entries)),
            )?;
        }
        let selections = deck.path("sc");
        if !selections.is_array()
            || selections.size() != 1
            || !selections.path_index(0).is_object()
            || !selections.path_index(0).is_empty()
        {
            self.refuse.refuse(
                "an NPC tower selection the replay writes other than one empty entry",
                format!("{where_}.sc"),
            )?;
        }
        self.mapping.insert(
            "battle.deckN.sp (NPC)".to_owned(),
            "checked: one empty entry per card of the NPC's predefined deck, the client holding none"
                .to_owned(),
        );
        self.mapping.insert(
            "battle.deckN.sc (NPC)".to_owned(),
            format!(
                "consumed: one empty entry, the NPC's towers {NPC_TOWERS} at level index 0, the \
                 king at its player data's kt"
            ),
        );
        Ok(())
    }

    fn card(&self, name: &str) -> Scenario<Option<&'s GameRow>> {
        for table in CARD_TABLES {
            if self.tables.table(table)?.has(name) {
                return Ok(Some(self.tables.table(table)?.row(name)?));
            }
        }
        Ok(None)
    }
}

/// Whether a row sets a column to anything but an empty text, an empty list or false.
pub fn set(row: &GameRow, column: &str) -> bool {
    let Some(value) = row.value(column) else {
        return false;
    };
    !(value.is_textual() && value.as_text().is_empty())
        && !(value.is_array() && value.is_empty())
        && !(value.is_boolean() && !value.as_boolean())
}

/// A list as `[a, b]`.
pub(crate) fn bracket_list<T: std::fmt::Display>(items: &[T]) -> String {
    let parts: Vec<String> = items.iter().map(ToString::to_string).collect();
    format!("[{}]", parts.join(", "))
}
