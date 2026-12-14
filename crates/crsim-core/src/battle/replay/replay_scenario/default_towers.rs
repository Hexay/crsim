// Native-derived.
//! The towers of a deck with no tower selection: no `sc` (clan war, ClassicDecks) or one `sc`
//! entry with no `d` (MirrorDeck, and some Friendly decks). The game builds the default
//! selection, King_PrincessTowers (support_cards row 0).

use std::sync::Arc;

use crsim_tables::JNode;

use super::constants::*;
use super::ReplayScenario;
use crate::battle::replay::scenario_error::Scenario;
use crate::battle::unit::standard1v1_battle::Towers;

const DEFAULT_TOWERS: &str = "King_PrincessTowers";
const SUPPORT_CARDS: &str = "support_cards";

impl ReplayScenario {
    /// Whether a deck holds no tower selection: no `sc`, or `sc` [{}].
    pub(super) fn holds_no_tower_selection(deck: JNode<'_>) -> bool {
        match deck.get("sc") {
            None => true,
            Some(sc) => sc.size() == 1 && sc.get_index(0).is_some_and(|s| s.is_object() && s.size() == 0),
        }
    }

    /// King_PrincessTowers: under Friendly at the Friendly tower level; else the princess slots at
    /// level index king level less 1 (Ladder's usual pairing), the king at the side's king level.
    pub(super) fn default_towers(&mut self, side: i32) -> Scenario<Towers> {
        let tables = Arc::clone(&self.tables);
        let card = tables.table(SUPPORT_CARDS)?.row(DEFAULT_TOWERS)?;
        let spawn_group = if self.team_vs_team() { self.team_spawn_group(card)? } else { card.string("SpawnGroup")? };
        self.put(
            "battle.deckN (no tower selection: no sc, or sc [{}])",
            "consumed: the side's towers are King_PrincessTowers, under Friendly at the Friendly tower \
             level, else the princess slots at the king level less 1 as a level index (plus the support \
             rarity's RelativeLevel plus 1)",
        );
        if self.friendly_level > 0 {
            return Ok(Towers { spawn_group, king_level: self.friendly_level, level: self.friendly_level });
        }
        let rarity = tables.table(SUPPORT_RARITIES)?.row(&card.string("Rarity")?)?;
        let king_level = self.king_level(side);
        let level_index = king_level - 1;
        if level_index >= rarity.int_value("LevelCount")? {
            self.refuse(
                format!("a king level past the levels of the tower rarity {}, with no tower selection", rarity.name()),
                format!("battle.hbd[{side}].kt={king_level}"),
            )?;
        }
        Ok(Towers { spawn_group, king_level, level: level_index + rarity.int_value("RelativeLevel")? + 1 })
    }
}
