//! ReplayScenario's commands: a card play's checks against its deck card, an ability command, and
//! the given tick and side every command names.

use std::sync::Arc;

use crsim_tables::JNode;

use super::constants::*;
use super::doc_17_456;
use super::items::describe;
use crate::battle::data::client_17_456;
use super::{ReplayScenario, required};
use crate::battle::r#match::evolution_item::EvolutionItem;
use crate::battle::r#match::match_side::MatchSide;
use crate::battle::replay::json_text::json_text_or_null;
use crate::battle::replay::scenario_plan::{Ability, Play};
use crate::battle::replay::scenario_error::{Scenario, ScenarioError};

/// The decks as read: cards, levels as given and as raised, slot flags, and accounts, per side.
pub(super) struct Decks<'d> {
    pub decks: &'d [Vec<String>],
    pub deck_levels: &'d [Vec<i32>],
    pub raised_levels: &'d [Vec<i32>],
    pub slot_flags: &'d [Vec<i32>],
    pub accounts: &'d [[i32; 2]],
}

impl ReplayScenario {
    pub(super) fn command(
        &mut self,
        command: JNode<'_>,
        index: i32,
        decks: &Decks<'_>,
        plays: &mut Vec<Play>,
        abilities: &mut Vec<Ability>,
    ) -> Scenario<()> {
        let field = format!("cmd[{index}]");
        let kind = required(command, "ct")?.as_int();
        let Some(command_types) = self.command_types.clone() else {
            return Err(ScenarioError::unsupported(
                format!(
                    "the command type {kind} of data version {}, whose command types are not \
                     established",
                    self.tables.version()
                ),
                format!("{field}.ct"),
            ));
        };
        if kind == command_types.play {
            plays.push(self.play(command, index, decks)?);
        } else if kind == command_types.ability {
            abilities.push(self.ability(command, index, decks.accounts)?);
        } else if self.drafted == Some(kind) || self.is_deck_pick(kind) {
            // read_draft / read_pick / best_of_plan read it
        } else if kind == super::augment::SELECT && self.augment_select(command, index, decks.accounts)? {
        } else {
            return Err(ScenarioError::unsupported(
                format!("the command type {kind}"),
                format!("{field}.ct"),
            ));
        }
        Ok(())
    }

    fn play(&mut self, command: JNode<'_>, index: i32, decks: &Decks<'_>) -> Scenario<Play> {
        let format = self.format();
        let field = format!("cmd[{index}]");
        let body = required(command, "c")?;
        self.only_fields(command, &field, &["ct", "c"])?;
        let known: &[&str] = if client_17_456::plays(self.tables.version()) {
            &["t", "t2", "idHi", "idLo", "px", "py", "sid", "sel", doc_17_456::DRAG]
        } else {
            &["t", "t2", "idHi", "idLo", "px", "py", "sid", "sel"]
        };
        self.only_fields(body, &format!("{field}.c"), known)?;
        self.drag(body, &format!("{field}.c"))?;
        self.pin(body, "sid", "-1")?;
        let side = side(body, &field, decks.accounts)?;
        let item = required(body, "sel")?;
        self.only_fields(item, &format!("{field}.c.sel"), &["os", "fs", "pd"])?;
        if let Some(play) = self.augmented_play(body, item, index, side, decks)? {
            return Ok(play);
        }
        let tables = Arc::clone(&self.tables);
        let card = self.card_row(&tables, required(item, "os")?.as_int(), &format!("{field}.c.sel.os"))?;
        let s = side as usize;
        let Some(deck_index) = decks.decks[s].iter().position(|name| name == card.name()) else {
            return Err(ScenarioError::argument(format!(
                "{field} plays {}, which is not in side {side}'s deck",
                card.name()
            )));
        };
        let level = decks.deck_levels[s][deck_index];
        let raised = decks.raised_levels[s][deck_index];
        let slots = decks.slot_flags[s][deck_index];
        let deck_index = self.deck_slot(deck_index) as i32;
        let packed = required(item, "pd")?.as_int();
        if raised != level
            && (card.bool(MIRROR_COLUMN)? || !card.string(CUSTOM_CLASS_COLUMN)?.is_empty())
        {
            return Err(ScenarioError::unsupported(
                format!(
                    "a play of {} at level {level}, which the card level minimum raises to \
                     {raised}: a Mirror's or a variant card's item level under the raise is in no \
                     reference",
                    card.name()
                ),
                format!("{field}.c.sel.pd={packed}"),
            ));
        }
        if card.bool(MIRROR_COLUMN)? {
            return self.mirror_play(body, item, index, side, card, deck_index, level, slots, packed);
        }
        if item.has("fs") {
            return Err(ScenarioError::unsupported(
                format!("a repeated card on a play of {}, which is not the Mirror", card.name()),
                format!("{field}.c.sel.fs={}", json_text_or_null(item.get("fs"))),
            ));
        }
        if !card.string(CUSTOM_CLASS_COLUMN)?.is_empty() {
            let variant = self.records.match_card(card.name())?.variant.clone();
            return self.variant_play(body, index, side, card, deck_index, level, slots, packed, variant);
        }
        let packed_field = packed & ITEM_FIELD_MASK;
        let packed_option = ushr(packed, ITEM_OPTION_SHIFT) & ITEM_OPTION_MASK;
        let packed_count = ushr(packed, ITEM_COUNT_SHIFT) & ITEM_COUNT_MASK;
        let packed_level = ushr(packed, ITEM_LEVEL_SHIFT) & ITEM_LEVEL_MASK;
        let packed_cosmetic = ushr(packed, ITEM_COSMETIC_SHIFT) & ITEM_COSMETIC_MASK;
        let packed_flags = ushr(packed, ITEM_FLAGS_SHIFT) & ITEM_FLAGS_MASK;
        let packed_index = ushr(packed, ITEM_INDEX_SHIFT) & ITEM_INDEX_MASK;
        let packed_cost = ushr(packed, ITEM_COST_SHIFT);
        let form_field = if (slots & MatchSide::HERO_SLOT) != 0 { EvolutionItem::HERO } else { 0 };
        let evolution_slot = (slots & MatchSide::EVOLUTION_SLOT) != 0;
        let field_allowed = if evolution_slot {
            (packed_field == form_field || packed_field == EvolutionItem::EVOLVED) && packed_count >= 1
        } else {
            packed_field == form_field && packed_count == 0
        };
        let play_level = packed_level + 1;
        if (play_level != level && play_level != raised)
            || packed_index != deck_index + 1
            || packed_flags != slots
            || packed_option != 0
            || (packed_cosmetic != 0 && !format.cosmetic_carried)
            || !field_allowed
            || (packed_field == 0 && packed_cost != card.int_value("ManaCost")?)
        {
            return Err(ScenarioError::unsupported(
                "a play whose packed item is not one its deck card can carry",
                format!(
                    "{field}.c.sel.pd={packed} ({}) for {} at deck index {deck_index}, slot flags \
                     {slots} and level {level}{}",
                    describe(packed),
                    card.name(),
                    if raised != level {
                        format!(" (raised to {raised} by the card level minimum)")
                    } else {
                        String::new()
                    }
                ),
            ));
        }
        Ok(Play {
            index,
            given_tick: given_tick(body, index)?,
            run_tick: required(body, "t2")?.as_int(),
            side,
            card: card.name().to_owned(),
            level: play_level,
            x: required(body, "px")?.as_int(),
            y: required(body, "py")?.as_int(),
            item: packed,
            repeats: None,
            option: None,
            augmented: None,
        })
    }

    fn ability(&mut self, command: JNode<'_>, index: i32, accounts: &[[i32; 2]]) -> Scenario<Ability> {
        let field = format!("cmd[{index}]");
        let body = required(command, "c")?;
        self.only_fields(command, &field, &["ct", "c"])?;
        self.only_fields(body, &format!("{field}.c"), &["t", "t2", "idHi", "idLo", "cgid"])?;
        Ok(Ability {
            index,
            given_tick: given_tick(body, index)?,
            run_tick: required(body, "t2")?.as_int(),
            side: side(body, &field, accounts)?,
            object_id: required(body, "cgid")?.as_int(),
        })
    }
}

pub(super) fn given_tick(body: JNode<'_>, index: i32) -> Scenario<i32> {
    let field = format!("cmd[{index}].c");
    let given = required(body, "t")?.as_int();
    let run = required(body, "t2")?.as_int();
    if given < 1 {
        return Err(ScenarioError::unsupported(
            "a command given before tick 1, which a player's client never stamps",
            format!("{field}.t={given}"),
        ));
    }
    if run.wrapping_sub(given) != PLAY_DELAY_TICKS {
        return Err(ScenarioError::unsupported(
            format!(
                "a command run {} ticks after it was given, where the game runs every command \
                 {PLAY_DELAY_TICKS} ticks after, which no battle of the game holds",
                run.wrapping_sub(given)
            ),
            format!("{field}.t={given}, {field}.t2={run}"),
        ));
    }
    Ok(given)
}

pub(super) fn side(body: JNode<'_>, field: &str, accounts: &[[i32; 2]]) -> Scenario<i32> {
    let hi = required(body, "idHi")?.as_int();
    let lo = required(body, "idLo")?.as_int();
    let mut side = -1;
    for (s, account) in accounts.iter().enumerate() {
        if account[0] == hi && account[1] == lo {
            side = s as i32;
        }
    }
    if side < 0 {
        return Err(ScenarioError::argument(format!(
            "{field} names the account {hi}/{lo}"
        )));
    }
    Ok(side)
}
