//! The argument checks of a reset: decks, slot flags, side setups; and a replay's setups.

use std::collections::{BTreeSet, HashSet};

use crsim_core::battle::replay::replay_scenario::BUILT_TOWER_SELECTIONS;
use crsim_core::battle::replay::scenario_plan::ScenarioPlan;
use crsim_tables::battle::data::game_row::GameRow;

use super::LadderEnv;
use crate::config::SideSetup;
use crate::schema::{DECK_SIZE, SLOT_EVOLUTION, SLOT_HERO};
use crate::vocab::DECK_TABLES;

const SUPPORT_CARDS: &str = "support_cards";
const SUPPORT_RARITIES: &str = "support_rarities";
const RARITIES: &str = "rarities";
const EXP_LEVELS: &str = "exp_levels";

pub fn check_slot_flags(slots: &[i32]) -> Result<(), String> {
    if slots.len() != DECK_SIZE as usize {
        return Err(format!(
            "a deck's slot flags are {DECK_SIZE} values, one per card, got {}",
            bracket_ints(slots)
        ));
    }
    if slots.iter().any(|&f| !(0..=(SLOT_EVOLUTION | SLOT_HERO)).contains(&f)) {
        return Err(format!(
            "a deck's slot flags are 0 to 3 (evolution 1, hero 2), got {}",
            bracket_ints(slots)
        ));
    }
    Ok(())
}

pub fn bracket_ints(values: &[i32]) -> String {
    let inner: Vec<String> = values.iter().map(i32::to_string).collect();
    format!("[{}]", inner.join(", "))
}

fn bracket_list(values: &[String]) -> String {
    format!("[{}]", values.join(", "))
}

fn row_err<T>(r: Result<T, impl std::fmt::Debug>) -> Result<T, String> {
    r.map_err(|e| format!("{e:?}"))
}

impl LadderEnv {
    pub fn check_deck(&self, deck: &[String], slots: &[i32]) -> Result<(), String> {
        check_slot_flags(slots)?;
        if deck.len() != DECK_SIZE as usize {
            return Err(format!("a deck of {DECK_SIZE} cards, got {}: {}", deck.len(), bracket_list(deck)));
        }
        let vocabulary = &self.shared.vocabulary;
        let mut seen = HashSet::new();
        for card in deck {
            if !vocabulary.is_deck_card(card) {
                return Err(format!("the tables ({}) have no card named {card}", vocabulary.data_version()));
            }
            if !seen.insert(card) {
                return Err(format!("a deck holds {card} twice: {}", bracket_list(deck)));
            }
        }
        Ok(())
    }

    pub fn check_setup(&self, deck: &[String], setup: Option<&SideSetup>) -> Result<(), String> {
        let Some(setup) = setup else { return Ok(()) };
        let tables = &self.shared.tables;
        let towers = setup.towers.as_str();
        if !BUILT_TOWER_SELECTIONS.contains(&towers) {
            let mut built: Vec<&str> = BUILT_TOWER_SELECTIONS.to_vec();
            built.sort();
            return Err(format!(
                "the tower selection {towers} is not one the battle core builds: {}",
                built.join(", ")
            ));
        }
        let support = row_err(tables.table(SUPPORT_CARDS))?;
        if !support.has(towers) {
            return Err(format!("the tables ({}) have no tower selection named {towers}", tables.version()));
        }
        let selection = row_err(support.row(towers))?;
        let rarity = row_err(selection.string("Rarity"))?;
        check_level(
            &format!("the towers of {towers}"),
            setup.tower_level,
            row_err(row_err(tables.table(SUPPORT_RARITIES))?.row(&rarity))?,
        )?;
        self.check_king_level(setup.king_level)?;
        if setup.card_levels.len() != deck.len() {
            return Err(format!(
                "a side setup gives one card level per deck card, {}, got {}",
                deck.len(),
                setup.card_levels.len()
            ));
        }
        for (index, name) in deck.iter().enumerate() {
            let card = self.deck_card(name)?;
            let rarity = row_err(card.string("Rarity"))?;
            let rarities = row_err(tables.table(RARITIES))?;
            check_level(card.name(), setup.card_levels[index], row_err(rarities.row(&rarity))?)?;
        }
        Ok(())
    }

    fn check_king_level(&self, level: i32) -> Result<(), String> {
        if level < 1 {
            return Err(format!("a king level is counted from 1, got {level}"));
        }
        let tables = &self.shared.tables;
        if !tables.table_names().iter().any(|t| t == EXP_LEVELS) {
            return Ok(());
        }
        let mut given = BTreeSet::new();
        for row in row_err(tables.table(EXP_LEVELS))?.rows() {
            given.insert(row_err(row.int_value("SummonerLevel"))?);
        }
        if !given.contains(&level) {
            let listed: Vec<String> = given.iter().map(i32::to_string).collect();
            return Err(format!(
                "a king level of {level}, which no row of the {EXP_LEVELS} table gives as its summoner level: [{}]",
                listed.join(", ")
            ));
        }
        Ok(())
    }

    fn deck_card(&self, card: &str) -> Result<&GameRow, String> {
        let tables = &self.shared.tables;
        for table in DECK_TABLES {
            let table = row_err(tables.table(table))?;
            if table.has(card) {
                return row_err(table.row(card));
            }
        }
        Err(format!("the tables ({}) have no card named {card}", tables.version()))
    }

    /// The side setups a replay's plan plays: the selection whose spawn group its towers name.
    pub fn setups_of(&self, plan: &ScenarioPlan) -> Result<Vec<SideSetup>, String> {
        let towers = plan.raised_towers();
        let levels = plan.raised_deck_levels();
        let support = row_err(self.shared.tables.table(SUPPORT_CARDS))?;
        let mut built: Vec<&str> = BUILT_TOWER_SELECTIONS.to_vec();
        built.sort();
        let mut out = Vec::new();
        for side in 0..2 {
            let own = &towers[side];
            let mut selection = None;
            for name in &built {
                if support.has(name) && self.spawn_group(name)? == own.spawn_group {
                    selection = Some(*name);
                    break;
                }
            }
            let Some(selection) = selection else {
                return Err(format!(
                    "side {side}'s towers of spawn group {}, which no tower selection the battle core builds places",
                    own.spawn_group
                ));
            };
            out.push(SideSetup {
                towers: selection.to_owned(),
                king_level: own.king_level,
                tower_level: own.level,
                card_levels: levels[side].clone(),
            });
        }
        Ok(out)
    }

    pub(crate) fn spawn_group(&self, towers: &str) -> Result<String, String> {
        let support = row_err(self.shared.tables.table(SUPPORT_CARDS))?;
        row_err(row_err(support.row(towers))?.string("SpawnGroup"))
    }
}

fn check_level(what: &str, level: i32, rarity: &GameRow) -> Result<(), String> {
    let relative = row_err(rarity.int_value("RelativeLevel"))?;
    let first = relative + 1;
    let last = row_err(rarity.int_value("LevelCount"))? + relative;
    if level < first || level > last {
        return Err(format!(
            "{what} at level {level}, outside the levels of the rarity {}: {first} to {last}",
            rarity.name()
        ));
    }
    Ok(())
}
