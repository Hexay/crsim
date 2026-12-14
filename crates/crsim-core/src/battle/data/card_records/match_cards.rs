//! CardRecords' match card: what the match reads of a card, its variant options and its other
//! forms.

use crsim_tables::battle::data::game_row::GameRow;

use super::{CardRecords, SPELLS_EVOLVED, SPELLS_HERO_FORM, card_row, card_table};
use crate::battle::data::battle_records::BattleRecords;
use crate::battle::data::failure::{Built, Failure, check_argument};
use crate::battle::data::row_reader::{array_of, set};
use crate::battle::r#match::match_card::MatchCard;
use crate::battle::r#match::spell_variant::{SpellVariant, SpellVariantOption};

/// The card forms by name; a form's number is the one the evolution field matches.
const CARD_FORMS: [(&str, i32); 5] = [
    ("BasicForm", 0),
    ("EvoForm", 1),
    ("HeroForm", 2),
    ("AutoChessForm", 3),
    ("FlexSlot", 5),
];

/// The class a card row names to be played as one of its options.
const SPELL_VARIANT_CLASS: &str = "LogicBattleSpellVariantData";

/// How many ten-thousandths an option's trigger is stored as, for each unit of the column.
const TRIGGER_SCALE: i32 = 10;

impl CardRecords {
    /// What the match reads of a card. A row's form is its card form column, else the evolved
    /// form for a row of the evolved cards, the hero form for a row of the hero forms, else the
    /// basic form; each of its EvolvedSpells is its own match card.
    pub fn match_card(&self, records: &BattleRecords, name: &str) -> Built<MatchCard> {
        let tables = records.tables();
        let table = card_table(tables, name)?;
        let row = tables.table(table)?.row(name)?;
        let form = if set(row, "CardForm") {
            let written = row.string("CardForm")?;
            let named = CARD_FORMS.iter().find(|(n, _)| *n == written).map(|(_, f)| *f);
            check_argument(named.is_some(), || format!("{name} has the card form {written}"))?;
            named.expect("checked")
        } else if table == SPELLS_EVOLVED {
            MatchCard::EVO_FORM
        } else if table == SPELLS_HERO_FORM {
            MatchCard::HERO_FORM
        } else {
            MatchCard::BASIC_FORM
        };
        // The list is a single name on a row with one other form.
        let mut evolved = Vec::new();
        match row.value("EvolvedSpells") {
            Some(listed) if listed.is_array() => {
                for element in listed.elements() {
                    let spell = row.text_element("EvolvedSpells", element)?;
                    evolved.push(self.match_card(records, &spell)?);
                }
            }
            _ => {
                let spell = row.string("EvolvedSpells")?;
                if !spell.is_empty() {
                    evolved.push(self.match_card(records, &spell)?);
                }
            }
        }
        Ok(MatchCard {
            name: row.name().to_owned(),
            cost: row.int_value("ManaCost")?,
            force_to_starting_hand: row.bool("ForceToStartingHand")?,
            omit_from_starting_hand: row.bool("OmitFromStartingHand")?,
            elixir_production_stop_time_ms: row.int_value("ElixirProductionStopTime")?,
            mirror: row.bool("Mirror")?,
            variant: self.variant(records, row)?,
            // Unset, a Mirror repeats the card itself.
            mirror_uses_root_spell: !row.has("MirrorUsesRootSpell")
                || row.bool("MirrorUsesRootSpell")?,
            dark_elixir_cost: row.int_value("DarkElixirCost")?,
            form,
            evolved_spells: evolved,
        })
    }

    /// The options a card is played as when its custom class makes it a variant, or None for any
    /// other card. An option row that is the Mirror or takes its cost from the king's elixir is
    /// refused, as is any other custom class.
    fn variant(&self, records: &BattleRecords, row: &GameRow) -> Built<Option<SpellVariant>> {
        let kind = row.string("CustomClassType")?;
        if kind.is_empty() {
            return Ok(None);
        }
        if kind != SPELL_VARIANT_CLASS {
            return Err(Failure::unsupported(format!(
                "{} is of the class {kind}, which a match does not model",
                row.name()
            )));
        }
        let mut options = Vec::new();
        for listed in array_of(row, "Options")? {
            let option = row.table_element("Options", listed)?;
            check_argument(option.has_non_null("SpellData"), || {
                format!("{} has an option with no card", row.name())
            })?;
            let spell = card_row(records.tables(), &row.text_field("Options", option, "SpellData")?)?;
            if spell.bool("Mirror")? || spell.bool("ManaCostFromSummonerMana")? {
                return Err(Failure::unsupported(format!(
                    "{}'s option {} costs other than its own cost, which no option does",
                    row.name(),
                    spell.name()
                )));
            }
            options.push(SpellVariantOption {
                spell: spell.name().to_owned(),
                trigger: row.int_field("Options", option, "AvailableManaTrigger", 0)?
                    * TRIGGER_SCALE,
                precast_pending_time_ms: row.int_field("Options", option, "PrecastPendingTime", 0)?,
                cost: spell.int_value("ManaCost")?,
                elixir_production_stop_time_ms: spell.int_value("ElixirProductionStopTime")?,
            });
        }
        Ok(Some(SpellVariant::new(row.bool("UseProjectedTimeSummon")?, options)?))
    }
}
