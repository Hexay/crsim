//! ReplayScenario's checks of a played item against the item the battle builds (ReplayBattle calls
//! them as each play runs), the packed item's description, and the command fields' mapping.

use super::constants::*;
use super::ReplayScenario;
use crate::battle::r#match::evolution_item::EvolutionItem;
use crate::battle::r#match::match_side::MatchSide;
use crate::battle::r#match::mirror_item::MirrorItem;
use crate::battle::r#match::variant_item::VariantItem;
use crate::battle::replay::replay_format::ReplayFormat;
use crate::battle::replay::scenario_plan::Play;
use crate::battle::replay::scenario_error::UnsupportedScenario;

impl ReplayScenario {
    pub fn check_item(
        play: &Play,
        slot_flags: i32,
        built: Option<&EvolutionItem>,
        client_17_456: bool,
    ) -> Result<(), UnsupportedScenario> {
        let field = format!("cmd[{}].c.sel.pd={}", play.index, play.item);
        let Some(built) = built else {
            return Err(UnsupportedScenario::new(
                "a play the simulator ran without building its deck card's item",
                field,
            ));
        };
        let count = expected_count(play.item, slot_flags, built.count, client_17_456);
        let from_deck = play.item
            & !(ITEM_FIELD_MASK
                | ITEM_COUNT_MASK.wrapping_shl(ITEM_COUNT_SHIFT)
                | (-1i32).wrapping_shl(ITEM_COST_SHIFT));
        let expected = from_deck
            | (built.field & ITEM_FIELD_MASK)
            | (count & ITEM_COUNT_MASK).wrapping_shl(ITEM_COUNT_SHIFT)
            | built.cost.wrapping_shl(ITEM_COST_SHIFT);
        if expected != play.item {
            return Err(mismatch(&format!("cmd[{}].c.sel", play.index), play, expected));
        }
        Ok(())
    }

    /// The packed item's evolution field, which a 17.456 replay's play runs as (`GivenItem`).
    pub fn evolution_field(item: i32) -> i32 {
        item & ITEM_FIELD_MASK
    }

    pub fn check_mirror_item(
        play: &Play,
        built: Option<&MirrorItem>,
        client_17_456: bool,
    ) -> Result<(), UnsupportedScenario> {
        let field = format!("cmd[{}].c.sel", play.index);
        let Some(built) = built else {
            return Err(UnsupportedScenario::new(
                "a Mirror play the simulator ran without building its item",
                format!("{field}.pd={}", play.item),
            ));
        };
        let repeated = built.repeats.as_ref().map(|card| card.name.as_str());
        let repeats = play.repeats.as_ref().expect("a Mirror play names its repeated card");
        if Some(repeats.name.as_str()) != repeated {
            return Err(UnsupportedScenario::new(
                "a Mirror play whose repeated card is not the one the simulator's Mirror repeats",
                format!(
                    "{field}.fs={} ({}), where the simulator {}",
                    repeats.id,
                    repeats.name,
                    repeated.map_or_else(|| "has nothing to repeat".to_owned(), |r| format!("repeats {r}"))
                ),
            ));
        }
        let slot_flags = ushr(play.item, ITEM_FLAGS_SHIFT) & ITEM_FLAGS_MASK;
        let count = expected_count(play.item, slot_flags, built.count, client_17_456);
        let from_deck = play.item
            & !(ITEM_FIELD_MASK
                | ITEM_COUNT_MASK.wrapping_shl(ITEM_COUNT_SHIFT)
                | ITEM_LEVEL_MASK.wrapping_shl(ITEM_LEVEL_SHIFT)
                | ITEM_INDEX_MASK.wrapping_shl(ITEM_INDEX_SHIFT)
                | (-1i32).wrapping_shl(ITEM_COST_SHIFT));
        let expected = from_deck
            | (built.field & ITEM_FIELD_MASK)
            | (count & ITEM_COUNT_MASK).wrapping_shl(ITEM_COUNT_SHIFT)
            | (built.level_field & ITEM_LEVEL_MASK).wrapping_shl(ITEM_LEVEL_SHIFT)
            | (built.index.wrapping_add(1) & ITEM_INDEX_MASK).wrapping_shl(ITEM_INDEX_SHIFT)
            | built.cost.wrapping_shl(ITEM_COST_SHIFT);
        if expected != play.item {
            return Err(mismatch(&field, play, expected));
        }
        Ok(())
    }

    pub fn check_variant_item(
        play: &Play,
        built: Option<&VariantItem>,
    ) -> Result<(), UnsupportedScenario> {
        let field = format!("cmd[{}].c.sel", play.index);
        let Some(built) = built else {
            return Err(UnsupportedScenario::new(
                "a variant play the simulator ran without building its item",
                format!("{field}.pd={}", play.item),
            ));
        };
        let from_deck = play.item
            & !(ITEM_OPTION_MASK.wrapping_shl(ITEM_OPTION_SHIFT)
                | ITEM_INDEX_MASK.wrapping_shl(ITEM_INDEX_SHIFT)
                | (-1i32).wrapping_shl(ITEM_COST_SHIFT));
        let expected = from_deck
            | (built.option.wrapping_add(1) & ITEM_OPTION_MASK).wrapping_shl(ITEM_OPTION_SHIFT)
            | (built.index.wrapping_add(1) & ITEM_INDEX_MASK).wrapping_shl(ITEM_INDEX_SHIFT)
            | built.cost.wrapping_shl(ITEM_COST_SHIFT);
        if expected != play.item {
            return Err(mismatch(&field, play, expected));
        }
        Ok(())
    }

    /// Whether the play's item can only be checked as the battle runs it.
    pub fn depends_on_battle(play: &Play, slot_flags: i32) -> bool {
        play.repeats.is_some()
            || play.option.is_some()
            || (slot_flags & MatchSide::EVOLUTION_SLOT) != 0
            || (play.item & ITEM_FIELD_MASK) != 0
    }

    /// translate's mappings of the command fields, put after the commands are read.
    pub(super) fn put_command_mappings(&mut self, format: &ReplayFormat) {
        let play = self.command_types.as_ref().map_or(-1, |types| types.play);
        let ability = self.command_types.as_ref().map_or(-1, |types| types.ability);
        self.put(
            "cmd[i].ct",
            format!(
                "consumed: {play}, a card play, or {ability}, an ability command; any other is \
                 unsupported. Both kinds run in the scenario's order within a tick"
            ),
        );
        self.put(
            "cmd[i].c.t",
            "consumed: the tick the command was given on, Standard1v1Battle.play's or \
             useAbility's given tick, which the battle builds a play's item from as the player's \
             client built it; one before tick 1, which a client never stamps, is unsupported",
        );
        self.put(
            "cmd[i].c.t2",
            format!(
                "consumed: the tick the command runs on, Standard1v1Battle.play's or useAbility's \
                 tick; one other than {PLAY_DELAY_TICKS} ticks after the given tick, the delay the \
                 game runs every command at, is unsupported"
            ),
        );
        self.put(
            "cmd[i].c.idHi/idLo",
            "consumed: the commanding side, the side whose avatar has this account id",
        );
        self.put(
            "cmd[i].c.cgid",
            "consumed (ability command only): the game object id of the unit the command names, \
             Standard1v1Battle.useAbility's object id; the command names no row and no play",
        );
        self.put("cmd[i].c.px/py", "consumed: the requested point in game units, as given");
        self.put("cmd[i].c.sid", "pinned: -1");
        self.put("cmd[i].c.sel.os", "consumed: the card row played, which must be in the deck");
        self.put("cmd[i].c.sel.pd", item_mapping(format));
        self.put(
            "cmd[i].c.sel.fs",
            "checked (a Mirror's play only, where it is required): the card row the item repeats, \
             against the card the simulator's Mirror repeats as the play runs, its side's last \
             card; the play runs as Standard1v1Battle.playMirror. Under client 17.456 the Mirror \
             repeats the card fs names and a card play runs as its pd evolution field, the count \
             field unread, as libg's playback does (GivenItem). On any other play it is \
             unsupported",
        );
    }
}

fn item_mapping(format: &ReplayFormat) -> String {
    format!(
        "checked: the packed item's level field (bits 10..16) against the deck card's level index \
         plus its rarity's RelativeLevel{}, its deck index field (bits 22..27) against the card's \
         deck index plus 1, its slot flags field (bits 19..21) against the deck{} evolution field \
         (bits 0..3), count field (bits 7..9) and cost field (bits 28..31) against the item the \
         simulator builds as the play runs, and as the scenario is read for a card outside the \
         evolution slot: the evolution field 2 for a hero slot's card, else 0, no count, and a \
         plain play's cost the card row's ManaCost. A Mirror's: its deck index and slot flags \
         fields as above, its option and cosmetic fields 0, its evolution and count fields as any \
         card's of its slot (in the evolution slot its count plus 1, in the hero slot the \
         evolution field 2), and its level field (the Mirror's plus the level offset) and cost \
         (the Mirror's plus the repeated card's) against the Mirror item the simulator builds as \
         the play runs. A variant card's: its deck index and level fields as above, its slot \
         flags, evolution, count and cosmetic fields 0, its option field one of the card's \
         options plus 1 and its cost that option's cost; the play runs as that option, as the \
         game's battle plays it (Standard1v1Battle.playVariant), and its option field, deck index \
         field and cost against the variant item the simulator builds as the play runs",
        if format.ladder_events {
            " or, for a card below the card level minimum, against the minimum less 1, the play \
             running at the level field plus 1"
        } else {
            ""
        },
        if format.cosmetic_carried {
            " card's, and its option field (bits 4..6) 0, its cosmetic field (bits 17..18) \
             carried, the card's cosmetic, no battle input, on every play; its"
        } else {
            " card's, and its option (bits 4..6) and cosmetic (bits 17..18) fields 0; its"
        }
    )
}

/// The count field a play must carry. Client 17.456 runs a play without reading it (its own count
/// moves as crsim's does, from the evolution field), so there it is the packed one.
fn expected_count(packed: i32, slot_flags: i32, count: i32, client_17_456: bool) -> i32 {
    if client_17_456 {
        ushr(packed, ITEM_COUNT_SHIFT) & ITEM_COUNT_MASK
    } else if (slot_flags & MatchSide::EVOLUTION_SLOT) != 0 {
        count + 1
    } else {
        0
    }
}

fn mismatch(field: &str, play: &Play, expected: i32) -> UnsupportedScenario {
    UnsupportedScenario::new(
        "a play whose packed item is not the item the simulator builds as it runs",
        format!(
            "{field}.pd={} ({}) for {}, where the simulator builds {expected} ({})",
            play.item,
            describe(play.item),
            play.card,
            describe(expected)
        ),
    )
}

pub(super) fn describe(packed: i32) -> String {
    format!(
        "evolution field {}, option field {}, count field {}, level field {}, cosmetic field {}, \
         slot flags field {}, deck index field {}, cost {}",
        packed & ITEM_FIELD_MASK,
        ushr(packed, ITEM_OPTION_SHIFT) & ITEM_OPTION_MASK,
        ushr(packed, ITEM_COUNT_SHIFT) & ITEM_COUNT_MASK,
        ushr(packed, ITEM_LEVEL_SHIFT) & ITEM_LEVEL_MASK,
        ushr(packed, ITEM_COSMETIC_SHIFT) & ITEM_COSMETIC_MASK,
        ushr(packed, ITEM_FLAGS_SHIFT) & ITEM_FLAGS_MASK,
        ushr(packed, ITEM_INDEX_SHIFT) & ITEM_INDEX_MASK,
        ushr(packed, ITEM_COST_SHIFT)
    )
}
