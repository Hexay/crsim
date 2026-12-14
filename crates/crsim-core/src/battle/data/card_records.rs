//! The cards of the battle: a deploy card, a match card, a card's champion and the card groups,
//! from the card tables. Split: the deploy card in `card_records/deploy_cards.rs`,
//! the match card in `card_records/match_cards.rs`; the lookups and card groups here. The facade's
//! methods are in `battle_records/cards.rs`.

mod deploy_cards;
mod match_cards;

use std::sync::Arc;

use crsim_tables::battle::data::game_row::GameRow;
use crsim_tables::battle::data::game_tables::GameTables;

use super::battle_records::BattleRecords;
use super::failure::{Built, Failure, check_argument};
use super::row_reader::set;
use super::client_17_456;
use crate::battle::deploy::deploy_card::DeployCard;
use crate::battle::unit::unit_data::UnitData;

const SPELLS_CHARACTERS: &str = "spells_characters";
const SPELLS_OTHER: &str = "spells_other";
const SPELLS_BUILDINGS: &str = "spells_buildings";
const SPELLS_EVOLVED: &str = "spells_evolved";
const SPELLS_HERO_FORM: &str = "spells_hero_form";
/// An augment's NewSpell (`match::augment`): only 17.456 tables built with the augment export have it.
pub const SPELLS_AUGMENT: &str = "spells_augment";
const AUGMENTS: &str = "augments";
const AUGMENT_UNPLAYED: [&str; 2] = ["PostSpawnAction", "ProjectileAngle"];

/// Refuses a play of an augment spell that sets a column crsim does not play. Only the play: a resolved augment
/// that is never played matches natively (craft MDA's Golem1).
pub fn check_augment_play(tables: &GameTables, name: &str) -> Built<()> {
    let row = tables.table(SPELLS_AUGMENT)?.row(name)?;
    // Native 072446 (GoblinDrill1): the CrazyArena spawn effect only plays a visual on the units.
    let effect_only = |column: &str| {
        column == "PostSpawnAction"
            && row
                .string(column)
                .ok()
                .and_then(|a| tables.action(&a).ok())
                .is_some_and(|a| a.class_type == "ActionPlayEffect")
    };
    match AUGMENT_UNPLAYED.iter().find(|c| set(row, c) && !effect_only(c)) {
        Some(column) => Err(Failure::unsupported(format!("a play of the augment spell {name}, which sets {column}"))),
        None => Ok(()),
    }
}

/// The card tables a card row is looked up in, in turn.
pub const CARD_TABLES: [&str; 5] = [
    SPELLS_CHARACTERS,
    SPELLS_BUILDINGS,
    SPELLS_OTHER,
    SPELLS_EVOLVED,
    SPELLS_HERO_FORM,
];

const CARD_GROUPS: &str = "card_groups";

#[derive(Debug, Default)]
pub struct CardRecords {}

impl CardRecords {
    pub fn new() -> Self {
        CardRecords::default()
    }

    /// A card as a play whose item names another card places it: the card's units, formation and
    /// list, with the staggers the named card's row sets (0 where it sets none).
    pub fn with_stagger_of_card(
        &self,
        records: &BattleRecords,
        card: &DeployCard,
        named: &str,
    ) -> Built<DeployCard> {
        let row = card_row(records.tables(), named)?;
        Ok(card.with_staggers(
            row.int_value("SummonDeployDelay")?,
            row.int_value("SummonDeployDelaySecond")?,
        ))
    }

    /// The champion a champion slot finds for a card: its linked champion character when that is
    /// a champion, else the champion the card summons; None for none.
    pub fn card_champion(&self, records: &BattleRecords, name: &str) -> Built<Option<Arc<UnitData>>> {
        let row = card_row(records.tables(), name)?;
        if set(row, "LinkedChampionCharacter") {
            let linked = records.unit(&row.string("LinkedChampionCharacter")?)?;
            if linked.champion {
                return Ok(Some(linked));
            }
        }
        Ok(self.card(records, name)?.champion().cloned())
    }

    /// Whether a card is a troop card: a row of the characters' cards.
    pub fn troop_card(&self, records: &BattleRecords, name: &str) -> Built<bool> {
        Ok(records.tables().table(SPELLS_CHARACTERS)?.has(name))
    }

    /// Whether a card is a spell card: a row of the other spells' cards.
    pub fn spell_card(&self, records: &BattleRecords, name: &str) -> Built<bool> {
        Ok(records.tables().table(SPELLS_OTHER)?.has(name))
    }

    /// Whether a card is a spell or building card: a row of the other spells' or the buildings'
    /// cards.
    pub fn spell_or_building_card(&self, records: &BattleRecords, name: &str) -> Built<bool> {
        let tables = records.tables();
        Ok(tables.table(SPELLS_OTHER)?.has(name) || tables.table(SPELLS_BUILDINGS)?.has(name))
    }

    /// The playable cards a card group lists for a play in any form but the hero form, in the
    /// row's order.
    pub fn card_group(&self, records: &BattleRecords, name: &str) -> Built<Vec<String>> {
        let row = card_group_row(records.tables(), name)?;
        let mut cards = row.strings("PlayableCards")?;
        // 17.456: a group's augment spells count as its cards (SkeletonArmy_chaos_3_Group; craft SVA t4138).
        if client_17_456::plays(records.tables().version()) && row.has("Augments") {
            cards.extend(row.strings("Augments")?);
        }
        Ok(cards)
    }

    /// The heroes a card group lists for a play of a row in the hero form, empty for none.
    pub fn card_group_heroes(&self, records: &BattleRecords, name: &str) -> Built<Vec<String>> {
        Ok(card_group_row(records.tables(), name)?.strings("Heroes")?)
    }
}

fn card_group_row<'t>(tables: &'t GameTables, name: &str) -> Built<&'t GameRow> {
    let table = tables.table(CARD_GROUPS)?;
    check_argument(table.has(name), || format!("the game tables have no card group {name}"))?;
    Ok(table.row(name)?)
}

/// The card an augment spell replaces (its augments row's OldSpell); None for any other card.
fn augmented_card(tables: &GameTables, name: &str) -> Built<Option<String>> {
    if card_table(tables, name)? != SPELLS_AUGMENT {
        return Ok(None);
    }
    let augments = tables.table(AUGMENTS)?;
    for row in augments.rows() {
        if row.string("NewSpell")? == name {
            return Ok(Some(row.string("OldSpell")?));
        }
    }
    Ok(None)
}

/// A card's row, looked up in the card tables in turn.
fn card_row<'t>(tables: &'t GameTables, name: &str) -> Built<&'t GameRow> {
    Ok(tables.table(card_table(tables, name)?)?.row(name)?)
}

/// The first card table that has a card.
fn card_table(tables: &GameTables, name: &str) -> Built<&'static str> {
    for table in CARD_TABLES {
        if tables.table(table)?.has(name) {
            return Ok(table);
        }
    }
    if tables.table(SPELLS_AUGMENT).is_ok_and(|t| t.has(name)) {
        return Ok(SPELLS_AUGMENT);
    }
    Err(Failure::argument(format!("the game tables have no card {name}")))
}
