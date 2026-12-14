//! ReplayScenario's tower selections, data id lookups, capture block and hidden side.

use std::sync::Arc;

use crsim_tables::JNode;
use crsim_tables::battle::data::game_row::GameRow;
use crsim_tables::battle::data::game_tables::GameTables;

use super::constants::*;
use super::{ReplayScenario, null_pointer, required, with};
use crate::battle::data::game_versions;
use crate::battle::replay::json_text::json_text;
use crate::battle::replay::npc_deck::Deck;
use crate::battle::replay::replay_capture::{self, ReplayCapture};
use crate::battle::replay::scenario_plan::ScenarioPlan;
use crate::battle::replay::scenario_error::{Scenario, ScenarioError};
use crate::battle::unit::standard1v1_battle::Towers;

impl ReplayScenario {
    pub(super) fn towers(&mut self, deck: JNode<'_>, side: i32) -> Scenario<Towers> {
        Ok(self.tower_selections(deck, side, 1)?.remove(0))
    }

    /// The deck's `count` tower selections in order: one, or one per deck of a best-of side (best_of.rs).
    pub(super) fn tower_selections(&mut self, deck: JNode<'_>, side: i32, count: usize) -> Scenario<Vec<Towers>> {
        let selections = required(deck, "sc")?;
        let field = format!("battle.deck{side}.sc");
        if selections.size() != count {
            return Err(ScenarioError::unsupported(
                format!("a deck with {} tower selections", selections.size()),
                field,
            ));
        }
        (0..count).map(|i| self.tower_selection(selections, &field, side, i)).collect()
    }

    fn tower_selection(&mut self, selections: JNode<'_>, field: &str, side: i32, i: usize) -> Scenario<Towers> {
        let format = self.format();
        let selection = selections
            .get_index(i)
            .ok_or_else(|| null_pointer("battle.deckN.sc is not a list"))?;
        let id = required(selection, "d")?.as_int();
        if id / IDS_PER_TABLE != SUPPORT_CARD_TABLE {
            return Err(ScenarioError::unsupported(
                format!("a tower selection of table {}", id / IDS_PER_TABLE),
                format!("{field}[{i}].d={id}"),
            ));
        }
        let tables = Arc::clone(&self.tables);
        let card = self.row(&tables, id, &format!("{field}[{i}].d"))?;
        if !BUILT_TOWER_SELECTIONS.contains(&card.name()) {
            self.refuse(
                format!(
                    "the tower selection {}, {}",
                    card.name(),
                    unbuilt_tower_selection(card.name()).unwrap_or("which is not modelled")
                ),
                format!("{field}[{i}].d={id}"),
            )?;
        }
        for (name, value) in &format.selection_pins {
            self.pin(selection, name, value)?;
        }
        let pinned = with(format.selection_pins.keys().map(String::as_str), &["d", "l"]);
        let known = with(format.selection_carried.iter().map(String::as_str), &pinned);
        self.only_fields(selection, &format!("{field}[{i}]"), &known)?;
        for name in &format.selection_carried {
            self.put(
                format!("battle.deckN.sc[0].{name}"),
                "carried: the tower card's count and flags, no battle input",
            );
        }
        let rarity = tables.table(SUPPORT_RARITIES)?.row(&card.string("Rarity")?)?;
        let level_index = required(selection, "l")?.as_int();
        let level_count = rarity.int_value("LevelCount")?;
        // Native-derived: 17.456 ladder sends a level index below 0 (level index + RelativeLevel + 1 >= 1).
        let lowest = if crate::battle::data::client_17_456::plays(tables.version()) {
            -rarity.int_value("RelativeLevel")?
        } else {
            0
        };
        if level_index < lowest || level_index >= level_count {
            self.refuse(
                format!(
                    "a tower level index outside the {level_count} levels of the selection's \
                     rarity {}",
                    rarity.name()
                ),
                format!("{field}[{i}].l={level_index}"),
            )?;
        }
        let mut built = BUILT_TOWER_SELECTIONS;
        built.sort();
        self.put(
            "battle.deckN.sc[0].d",
            format!(
                "consumed: the tower selection, a support card (table {SUPPORT_CARD_TABLE}), whose \
                 spawn group places the side's towers; only {}, the others unsupported",
                built.join(" and ")
            ),
        );
        self.put(
            "battle.deckN.sc[0].l",
            format!(
                "consumed: the towers' level index, 0 to the support rarity's LevelCount less 1; \
                 the princess slots' rows at the index plus the support rarity's RelativeLevel \
                 plus 1{}; the king row does not use it",
                if format.ladder_events { ", or at the card level minimum when below it" } else { "" }
            ),
        );
        let king_level = self.king_level(side);
        let spawn_group = if self.team_vs_team() {
            self.team_spawn_group(card)?
        } else {
            card.string("SpawnGroup")?
        };
        if self.friendly_level > 0 {
            self.put("battle.deckN.sc[0].l", TOWER_LEVEL_UNDER_FRIENDLY);
            self.put(
                format!("battle.hbd[i].{}", crate::battle::replay::replay_format::KING_LEVEL_FIELD),
                TOWER_LEVEL_UNDER_FRIENDLY,
            );
            return Ok(Towers {
                spawn_group,
                king_level: self.friendly_level,
                level: self.friendly_level,
            });
        }
        Ok(Towers {
            spawn_group,
            king_level,
            level: level_index + rarity.int_value("RelativeLevel")? + 1,
        })
    }

    pub(super) fn card_row<'t>(
        &mut self,
        tables: &'t GameTables,
        id: i32,
        field: &str,
    ) -> Scenario<&'t GameRow> {
        let row = self.row(tables, id, field)?;
        let table_id = id / IDS_PER_TABLE;
        if table_id != 26 && table_id != 27 && table_id != 28 {
            self.refuse(
                format!("a deck card of table {table_id} ({})", row.name()),
                format!("{field}={id}"),
            )?;
        }
        Ok(row)
    }

    /// The row a data id names, if the tables hold it.
    pub fn find(&self, id: i32) -> Scenario<Option<&GameRow>> {
        Self::find_in(&self.tables, id)
    }

    /// `find` against tables the caller holds.
    pub(super) fn find_in(tables: &GameTables, id: i32) -> Scenario<Option<&GameRow>> {
        let table_id = (id / IDS_PER_TABLE).to_string();
        let index = id % IDS_PER_TABLE;
        for name in tables.table_names() {
            let table = tables.table(&name)?;
            if table.id() == table_id {
                return Ok(table.rows().find(|row| row.index() == index));
            }
        }
        Ok(None)
    }

    pub(super) fn row<'t>(&self, tables: &'t GameTables, id: i32, field: &str) -> Scenario<&'t GameRow> {
        let table_id = (id / IDS_PER_TABLE).to_string();
        let index = id % IDS_PER_TABLE;
        for name in tables.table_names() {
            let table = tables.table(&name)?;
            if table.id() != table_id {
                continue;
            }
            for row in table.rows() {
                if row.index() == index {
                    return Ok(row);
                }
            }
            return Err(ScenarioError::argument(format!(
                "{field}={id} names no row of {name}"
            )));
        }
        Err(ScenarioError::unsupported(
            format!("a row of table {table_id}, which the game tables do not hold"),
            format!("{field}={id}"),
        ))
    }

    pub(super) fn capture(&mut self, scenario: JNode<'_>) -> Scenario<()> {
        let Some(block) = scenario.get(replay_capture::FIELD) else {
            return Ok(());
        };
        let field = replay_capture::FIELD;
        self.put(
            field,
            "checked: the data the replay was recorded on, as the tool that saved it names it \
             (client version, data version, content sha, capture time); its content sha and data \
             version must be the tables', and it is no battle input",
        );
        if !block.is_object() {
            self.refuse(
                "a capture block that is not an object",
                format!("{field}={}", json_text(block)),
            )?;
            return Ok(());
        }
        let known = with(replay_capture::FIELDS, &[replay_capture::OBSERVER_SIDE]);
        self.only_fields(block, field, &known)?;
        for name in replay_capture::FIELDS {
            if let Some(value) = block.get(name).filter(|value| !value.is_textual()) {
                self.refuse(
                    "a capture block field that is not a string",
                    format!("{field}.{name}={}", json_text(value)),
                )?;
            }
        }
        for name in [replay_capture::CLIENT_VERSION, replay_capture::CONTENT_SHA] {
            if block.get(name).is_none() {
                self.refuse(
                    format!("a capture block that names no {name}"),
                    format!("{field}.{name}"),
                )?;
            }
        }
        let Some(capture) = ReplayCapture::of(scenario) else {
            return Ok(());
        };
        let input = if capture.content_sha != self.tables.content_sha() {
            format!("{}={}", replay_capture::CONTENT_SHA, capture.content_sha)
        } else if let Some(version) =
            capture.content_version.as_ref().filter(|v| v.as_str() != self.tables.version())
        {
            format!("{}={version}", replay_capture::CONTENT_VERSION)
        } else {
            return Ok(());
        };
        self.refuse(
            format!(
                "a replay recorded on {}, read against the game tables of data version {} \
                 (content sha {})",
                capture.recorded_on(),
                self.tables.version(),
                self.tables.content_sha()
            ),
            format!("{field}.{input}"),
        )
    }

    pub(super) fn hidden_side(&mut self, scenario: JNode<'_>, npc: Option<&Deck>) -> Scenario<i32> {
        let block = scenario.path(replay_capture::FIELD);
        let Some(observer) = block.get(replay_capture::OBSERVER_SIDE) else {
            return Ok(npc.map_or(ScenarioPlan::NONE_HIDDEN, |npc| npc.side));
        };
        let input = format!(
            "{}.{}={}",
            replay_capture::FIELD,
            replay_capture::OBSERVER_SIDE,
            json_text(observer)
        );
        self.put(
            format!("{}.{}", replay_capture::FIELD, replay_capture::OBSERVER_SIDE),
            format!(
                "consumed: the side whose player's client recorded the battle live, 0 or 1, on \
                 client {}; the other side's deck is held hidden, its cards and levels read from \
                 the replay (the server's battle-log replay): an empty hand, its plays not gated \
                 on the hand",
                game_versions::CLIENT_16_635_1
            ),
        );
        let client = block.path(replay_capture::CLIENT_VERSION).as_text();
        if !observer.is_int() || observer.as_int() < 0 || observer.as_int() > 1 {
            self.refuse("an observer side that is not side 0 or 1", input)?;
            return Ok(ScenarioPlan::NONE_HIDDEN);
        }
        if client != game_versions::CLIENT_16_635_1 {
            self.refuse(
                format!("an observer side on client {client}, whose hidden deck is not established"),
                input.clone(),
            )?;
        }
        let hidden = 1 - observer.as_int();
        if npc.is_some_and(|npc| npc.side != hidden) {
            self.refuse("an observer side that is the NPC's", input)?;
        }
        Ok(hidden)
    }
}
