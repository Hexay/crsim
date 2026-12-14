// Native-derived.
//! A replay under an Augment component (MegaDraft): the players' augment pools (carried), the selection commands
//! (ct 163) and the plays of a card an augment swapped in, whose `os` is a hashed id (`hashed_id`).

use crsim_tables::JNode;

use super::constants::*;
use super::plays::{Decks, given_tick, side};
use super::{GAME_MODES, ReplayScenario, required};
use crate::battle::replay::mode_gate::verified_augment;
use crate::battle::replay::scenario_plan::{AugmentSelection, Play};
use crate::battle::replay::scenario_error::{Scenario, ScenarioError};

/// ct 163 (libg vtable 0x1bb74f0): `selidx`, the index of the candidate the side takes.
pub(super) const SELECT: i32 = 163;
/// A player entry's augment ids (libg JSON codec 0x1361368).
pub(super) const POOL_FIELD: &str = "agmtpool";

impl ReplayScenario {
    /// The packed item's cost, which an augmented play runs at (`play_augmented`).
    pub fn item_cost(item: i32) -> i32 {
        ushr(item, ITEM_COST_SHIFT)
    }

    pub(super) fn augments(&self) -> Scenario<bool> {
        Ok(verified_augment(self.tables.table(GAME_MODES)?.row(&self.played_mode)?))
    }

    /// The player-data field an augment mode adds, none for any other.
    pub(super) fn augment_pool_field(&mut self) -> Scenario<Option<&'static str>> {
        if !self.augments()? {
            return Ok(None);
        }
        self.put(
            format!("battle.hbd[i].{POOL_FIELD}"),
            "carried: the player's augment ids (hashed_id(\"Augment\", row)); libg clears and rebuilds the pool from \
             the drafted deck at pick end (0xff9084), before the first wave",
        );
        Ok(Some(POOL_FIELD))
    }

    /// A ct 163 command, kept for the plan; any other mode refuses it as an unknown command type.
    pub(super) fn augment_select(&mut self, command: JNode<'_>, index: i32, accounts: &[[i32; 2]]) -> Scenario<bool> {
        if !self.augments()? {
            return Ok(false);
        }
        let field = format!("cmd[{index}]");
        let body = required(command, "c")?;
        self.only_fields(command, &field, &["ct", "c"])?;
        self.only_fields(body, &format!("{field}.c"), &["t", "t2", "idHi", "idLo", "selidx"])?;
        let selidx = required(body, "selidx")?;
        if !selidx.is_int() {
            return Err(ScenarioError::unsupported("a selection whose selidx is not a number", format!("{field}.c.selidx")));
        }
        self.augment_selections.push(AugmentSelection {
            given_tick: given_tick(body, index)?,
            run_tick: required(body, "t2")?.as_int(),
            side: side(body, &field, accounts)?,
            index: selidx.as_int(),
        });
        self.put(
            format!("cmd[].ct={SELECT}"),
            "consumed: a side's augment selection {selidx}; the open offer resolves at its timer to that candidate, \
             or to candidate 0 for none or an index out of range (libg 0xff80ec, 0xff6844)",
        );
        Ok(true)
    }

    /// The selections read, their ticks after the pick phase; clears them for the next scenario.
    pub(super) fn take_augment_selections(&mut self, phase: i32) -> Vec<AugmentSelection> {
        let mut taken = std::mem::take(&mut self.augment_selections);
        for s in taken.iter_mut() {
            s.given_tick -= phase;
            s.run_tick -= phase;
        }
        taken
    }

    /// Under an augment mode, a play whose `os` names no row: a play of an augment of the deck card at the item's
    /// index, its NewSpell the SPELL_AUGMENT row `os` hashes to; the battle checks the cost as it runs. None for any
    /// other play.
    pub(super) fn augmented_play(&mut self, body: JNode<'_>, item: JNode<'_>, index: i32, side: i32, decks: &Decks<'_>) -> Scenario<Option<Play>> {
        let os = required(item, "os")?.as_int();
        if !self.augments()? || self.find(os)?.is_some() {
            return Ok(None);
        }
        let field = format!("cmd[{index}].c.sel");
        let table = self.tables.table(SPELLS_AUGMENT)?;
        let Some(new_spell) = table.rows().find(|r| hashed_id(SPELL_HASH, r.name()) == os).map(|r| r.name().to_owned()) else {
            return Err(ScenarioError::unsupported("a play whose os names no row, hashed or not", format!("{field}.os")));
        };
        let packed = required(item, "pd")?.as_int();
        let s = side as usize;
        let deck_index = (ushr(packed, ITEM_INDEX_SHIFT) & ITEM_INDEX_MASK) - 1;
        let Some(card) = usize::try_from(deck_index).ok().and_then(|i| decks.decks[s].get(i)) else {
            return Err(ScenarioError::unsupported("an augmented play whose item names no deck slot", format!("{field}.pd={packed}")));
        };
        let i = deck_index as usize;
        let (level, raised, slots) = (decks.deck_levels[s][i], decks.raised_levels[s][i], decks.slot_flags[s][i]);
        let play_level = (ushr(packed, ITEM_LEVEL_SHIFT) & ITEM_LEVEL_MASK) + 1;
        let plain = packed & (ITEM_FIELD_MASK | ITEM_OPTION_MASK << ITEM_OPTION_SHIFT | ITEM_COUNT_MASK << ITEM_COUNT_SHIFT);
        let flags = ushr(packed, ITEM_FLAGS_SHIFT) & ITEM_FLAGS_MASK;
        if (play_level != level && play_level != raised) || plain != 0 || flags != 0 || slots != 0 || item.has("fs") {
            return Err(ScenarioError::unsupported(
                "an augmented play whose packed item is not one a plain deck slot's card carries",
                format!("{field}.pd={packed} for the augment of {card} at slot flags {slots} and level {level}"),
            ));
        }
        self.put(
            "cmd[].c.sel.os (augmented)",
            "consumed: a card an augment swapped in, its SPELL_AUGMENT row by the id 17.456 hashes from its name \
             (`hashed_id`); it is cast from the slot of the deck card at the item's index, whatever the side's \
             resolved augments put there, at the item's cost",
        );
        Ok(Some(Play {
            index,
            given_tick: given_tick(body, index)?,
            run_tick: required(body, "t2")?.as_int(),
            side,
            card: card.clone(),
            level: play_level,
            x: required(body, "px")?.as_int(),
            y: required(body, "py")?.as_int(),
            item: packed,
            repeats: None,
            option: None,
            augmented: Some(new_spell),
        }))
    }
}

// Native-derived: every agmtpool id of the 5 walked MegaDraft replays is hashed_id("Augment", an AUGMENT row) and every
// augmented play's os hashed_id("Spell", a SPELL_AUGMENT row); no other basis fits.
/// The data id 17.456 gives a row of a table with no CSV index: FNV-1a 32 over the row type's name and the row's.
pub fn hashed_id(type_name: &str, row: &str) -> i32 {
    const BASIS: u32 = 0x811c_9dc5;
    const PRIME: u32 = 0x0100_0193;
    let bytes = type_name.bytes().chain(row.bytes());
    bytes.fold(BASIS, |h, b| (h ^ u32::from(b)).wrapping_mul(PRIME)) as i32
}
const SPELL_HASH: &str = "Spell";
const SPELLS_AUGMENT: &str = "spells_augment";
