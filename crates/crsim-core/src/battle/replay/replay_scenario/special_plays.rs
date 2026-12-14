//! ReplayScenario's Mirror and variant card plays: their packed items' checks and the plan's play.

use std::sync::Arc;

use crsim_tables::JNode;
use crsim_tables::battle::data::game_row::GameRow;

use super::constants::*;
use super::items::describe;
use super::plays::given_tick;
use super::{ReplayScenario, null_pointer, required};
use crate::battle::r#match::evolution_item::EvolutionItem;
use crate::battle::r#match::match_side::MatchSide;
use crate::battle::r#match::spell_variant::SpellVariant;
use crate::battle::replay::scenario_plan::{Play, Repeated, ScenarioPlanOption};
use crate::battle::replay::scenario_error::{Scenario, ScenarioError};

impl ReplayScenario {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn variant_play(
        &self,
        body: JNode<'_>,
        index: i32,
        side: i32,
        card: &GameRow,
        deck_index: i32,
        level: i32,
        slots: i32,
        packed: i32,
        variant: Option<SpellVariant>,
    ) -> Scenario<Play> {
        let format = self.format();
        let field = format!("cmd[{index}]");
        if slots != 0 {
            return Err(ScenarioError::unsupported(
                "a variant card in a deck's evolution or hero slot, whose item no reference holds",
                format!("battle.deck{side}.sp[{deck_index}].el={slots}"),
            ));
        }
        let variant = variant.ok_or_else(|| null_pointer("a variant card with no variant"))?;
        let option_field = ushr(packed, ITEM_OPTION_SHIFT) & ITEM_OPTION_MASK;
        if option_field < 1 || option_field > variant.options.len() as i32 {
            return Err(ScenarioError::unsupported(
                "a variant play whose option field names none of its card's options",
                format!(
                    "{field}.c.sel.pd={packed} ({}) for {}, which has {} options",
                    describe(packed),
                    card.name(),
                    variant.options.len()
                ),
            ));
        }
        let option = &variant.options[(option_field - 1) as usize];
        if (packed & ITEM_FIELD_MASK) != 0
            || (ushr(packed, ITEM_COUNT_SHIFT) & ITEM_COUNT_MASK) != 0
            || (ushr(packed, ITEM_LEVEL_SHIFT) & ITEM_LEVEL_MASK) != level - 1
            || ((ushr(packed, ITEM_COSMETIC_SHIFT) & ITEM_COSMETIC_MASK) != 0
                && !format.cosmetic_carried)
            || (ushr(packed, ITEM_FLAGS_SHIFT) & ITEM_FLAGS_MASK) != 0
            || (ushr(packed, ITEM_INDEX_SHIFT) & ITEM_INDEX_MASK) != deck_index + 1
            || ushr(packed, ITEM_COST_SHIFT) != option.cost
        {
            return Err(unfit(&field, packed, card, deck_index, slots, level));
        }
        Ok(Play {
            index,
            given_tick: given_tick(body, index)?,
            run_tick: required(body, "t2")?.as_int(),
            side,
            card: card.name().to_owned(),
            level,
            x: required(body, "px")?.as_int(),
            y: required(body, "py")?.as_int(),
            item: packed,
            repeats: None,
            option: Some(ScenarioPlanOption {
                index: option_field - 1,
                spell: option.spell.clone(),
                cost: option.cost,
            }),
            augmented: None,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn mirror_play(
        &self,
        body: JNode<'_>,
        item: JNode<'_>,
        index: i32,
        side: i32,
        card: &GameRow,
        deck_index: i32,
        level: i32,
        slots: i32,
        packed: i32,
    ) -> Scenario<Play> {
        let format = self.format();
        let field = format!("cmd[{index}]");
        if slots == (MatchSide::EVOLUTION_SLOT | MatchSide::HERO_SLOT) {
            return Err(ScenarioError::unsupported(
                "a Mirror in a slot that is both the evolution and the hero slot, whose item no \
                 reference holds",
                format!("battle.deck{side}.sp[{deck_index}].el={slots}"),
            ));
        }
        let Some(repeats) = item.get("fs") else {
            return Err(ScenarioError::unsupported(
                "a Mirror play whose item names no repeated card, which no reference holds",
                format!("{field}.c.sel"),
            ));
        };
        let tables = Arc::clone(&self.tables);
        let repeated = self.row(&tables, repeats.as_int(), &format!("{field}.c.sel.fs"))?;
        let packed_field = packed & ITEM_FIELD_MASK;
        let packed_count = ushr(packed, ITEM_COUNT_SHIFT) & ITEM_COUNT_MASK;
        let field_allowed = if (slots & MatchSide::EVOLUTION_SLOT) != 0 {
            (packed_field == 0 || packed_field == EvolutionItem::EVOLVED) && packed_count >= 1
        } else {
            packed_field
                == (if (slots & MatchSide::HERO_SLOT) != 0 { EvolutionItem::HERO } else { 0 })
                && packed_count == 0
        };
        if !field_allowed
            || (ushr(packed, ITEM_OPTION_SHIFT) & ITEM_OPTION_MASK) != 0
            || ((ushr(packed, ITEM_COSMETIC_SHIFT) & ITEM_COSMETIC_MASK) != 0
                && !format.cosmetic_carried)
            || (ushr(packed, ITEM_FLAGS_SHIFT) & ITEM_FLAGS_MASK) != slots
            || (ushr(packed, ITEM_INDEX_SHIFT) & ITEM_INDEX_MASK) != deck_index + 1
        {
            return Err(unfit(&field, packed, card, deck_index, slots, level));
        }
        Ok(Play {
            index,
            given_tick: given_tick(body, index)?,
            run_tick: required(body, "t2")?.as_int(),
            side,
            card: card.name().to_owned(),
            level,
            x: required(body, "px")?.as_int(),
            y: required(body, "py")?.as_int(),
            item: packed,
            repeats: Some(Repeated {
                id: repeats.as_int(),
                name: repeated.name().to_owned(),
            }),
            option: None,
            augmented: None,
        })
    }
}

/// The refusal of a Mirror's or variant card's packed item its deck card cannot carry.
fn unfit(field: &str, packed: i32, card: &GameRow, deck_index: i32, slots: i32, level: i32) -> ScenarioError {
    ScenarioError::unsupported(
        "a play whose packed item is not one its deck card can carry",
        format!(
            "{field}.c.sel.pd={packed} ({}) for {} at deck index {deck_index}, slot flags {slots} \
             and level {level}",
            describe(packed),
            card.name()
        ),
    )
}
