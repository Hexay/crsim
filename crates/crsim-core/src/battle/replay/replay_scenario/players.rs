//! ReplayScenario's players: their data (king levels, excluded evolutions), deck cards' slot flags
//! and levels, avatars and arenas.

use std::sync::Arc;

use crsim_tables::JNode;
use crsim_tables::battle::data::game_row::GameRow;

use super::constants::*;
use super::{ReplayScenario, null_pointer, required, with};
use crate::battle::r#match::match_side::MatchSide;
use crate::battle::replay::json_text::json_text;
use crate::battle::replay::replay_format::{self, ReplayFormat};
use crate::battle::replay::scenario_shape::ScenarioShape;
use crate::battle::replay::scenario_error::{Scenario, ScenarioError};

impl ReplayScenario {
    pub(super) fn player_data(&mut self, battle: JNode<'_>) -> Scenario<Vec<i32>> {
        if self.format().king_level_from_player_data() {
            return self.player_data_with_king_levels(battle);
        }
        let mut choices = Vec::new();
        for entry in required(battle, "hbd")?.elements() {
            if json_text(entry) != NO_EMOTES {
                self.refuse(
                    "a player's data other than one with no emotes listed, whose number of \
                     choices is not established",
                    format!("battle.hbd={}", json_text(entry)),
                )?;
            }
            choices.push(NO_EMOTES_CHOICES);
        }
        self.put(
            "battle.hbd[i]",
            format!(
                "consumed: Standard1v1Battle.addPlayerData, one entry each in order; only \
                 {NO_EMOTES}, whose data lists {NO_EMOTES_CHOICES} choice"
            ),
        );
        Ok(choices)
    }

    fn player_data_with_king_levels(&mut self, battle: JNode<'_>) -> Scenario<Vec<i32>> {
        let format = self.format();
        let player_data = format.player_data.as_deref().unwrap_or_default();
        self.king_levels.clear();
        self.excluded_evolutions.clear();
        let entries = required(battle, "hbd")?;
        if entries.size() != self.players {
            return Err(ScenarioError::unsupported(
                format!("players' data of {} entries, not one per side", entries.size()),
                "battle.hbd",
            ));
        }
        let mut choices = Vec::new();
        let level_count = self.tables.table("rarities")?.row("Common")?.int_value("LevelCount")?;
        for side in 0..self.players {
            let entry = entries
                .get_index(side)
                .ok_or_else(|| null_pointer("battle.hbd is not a list"))?;
            let field = format!("battle.hbd[{side}]");
            let mut known: Vec<&str> = player_data.iter().map(String::as_str).collect();
            if format.excluded_evolutions {
                known.push(replay_format::EXCLUDED_EVOLUTIONS_FIELD);
            }
            if self.records.game_mode_picks(&self.played_mode)? {
                known.push(super::pick::COLLECTION_FIELD);
            }
            known.extend(self.best_of.then_some(super::best_of::DECKS_FIELD));
            known.extend(self.augment_pool_field()?);
            self.only_fields(entry, &field, &known)?;
            self.pin_17_456_player_data(entry, &field)?;
            if format.excluded_evolutions {
                let excluded = self.excluded_evolutions_of(entry, &field)?;
                self.excluded_evolutions.push(excluded);
            }
            let level = required(entry, replay_format::KING_LEVEL_FIELD)?;
            if !level.is_int() || level.as_int() < 1 || level.as_int() > level_count {
                self.refuse(
                    format!("a king level outside the {level_count} levels of the king's Common rarity"),
                    format!("{field}.{}={}", replay_format::KING_LEVEL_FIELD, json_text(level)),
                )?;
            }
            self.king_levels.push(level.as_int());
            choices.push(self.skin_choices(entry));
        }
        self.put(
            "battle.hbd[i]",
            format!(
                "consumed: Standard1v1Battle.addPlayerData, one entry per side in order, each \
                 handed over as data that lists {NO_EMOTES_CHOICES} choice, as one with no emotes \
                 listed, or none where 17.456's `sk` selects no tower skin; the fields other than {} are carried, the emotes, skins, banner and \
                 profile, no battle input",
                replay_format::KING_LEVEL_FIELD
            ),
        );
        self.put(
            format!("battle.hbd[i].{}", replay_format::KING_LEVEL_FIELD),
            "consumed: the side's king level, counted from 1, 1 to the Common rarity's \
             LevelCount: the level its king row is created at",
        );
        if format.excluded_evolutions {
            self.put(
                format!("battle.hbd[i].{}", replay_format::EXCLUDED_EVOLUTIONS_FIELD),
                "consumed: the evolutions excluded from the battle, each a data id of a row the \
                 tables hold, carried per side into the match (ScenarioPlan.excludedEvolutions): \
                 an evolved Mirror repeats a card whose evolved row its side lists as the card \
                 itself, as a Mirror that is not evolved repeats it; no other play reads it, a \
                 card's own plays in an evolution slot, the Mirror's included, among them",
            );
        }
        Ok(choices)
    }

    /// `excludedEvolutions(entry, field)`.
    fn excluded_evolutions_of(&mut self, entry: JNode<'_>, field: &str) -> Scenario<Vec<String>> {
        let mut rows = Vec::new();
        let Some(listed) = entry.get(replay_format::EXCLUDED_EVOLUTIONS_FIELD) else {
            return Ok(rows);
        };
        let where_ = format!("{field}.{}", replay_format::EXCLUDED_EVOLUTIONS_FIELD);
        if !listed.is_array() {
            self.refuse(
                "excluded evolutions that are not a list of data ids",
                format!("{where_}={}", json_text(listed)),
            )?;
            return Ok(rows);
        }
        let tables = Arc::clone(&self.tables);
        for id in listed.elements() {
            let row = if id.is_int() { Self::find_in(&tables, id.as_int())? } else { None };
            let Some(row) = row else {
                self.refuse(
                    "an excluded evolution of no row the tables hold",
                    format!("{where_}={}", json_text(listed)),
                )?;
                continue;
            };
            rows.push(row.name().to_owned());
        }
        Ok(rows)
    }

    pub(super) fn slot_flags(&mut self, entry: JNode<'_>, field: &str) -> Scenario<i32> {
        let Some(value) = entry.get("el") else {
            return Ok(0);
        };
        if !value.is_int() || (value.as_int() & !MODELLED_SLOT_FLAGS) != 0 {
            self.refuse(
                format!(
                    "slot flags other than the evolution slot ({}) and the hero slot ({}), which \
                     the simulator has no input for",
                    MatchSide::EVOLUTION_SLOT,
                    MatchSide::HERO_SLOT
                ),
                format!("{field}.el={}", json_text(value)),
            )?;
            return Ok(value.as_int() & MODELLED_SLOT_FLAGS);
        }
        Ok(value.as_int())
    }

    pub(super) fn king_level(&self, side: i32) -> i32 {
        if !self.king_levels.is_empty() {
            self.capped_king(self.king_levels[side as usize])
        } else if self.shape == ScenarioShape::Generated {
            GENERATED_KING_LEVEL
        } else {
            KING_LEVEL
        }
    }

    pub(super) fn avatar(
        &mut self,
        avatar: JNode<'_>,
        side: i32,
        arenas: &mut Vec<Option<String>>,
    ) -> Scenario<[i32; 2]> {
        let format = self.format();
        let field = format!("battle.avatar{side}");
        for (name, value) in &format.avatar_pins {
            self.pin(avatar, name, value)?;
        }
        let arena = self.arena(required(avatar, "arena")?.as_int(), &format!("{field}.arena"))?;
        arenas.push(arena);
        let known = with(
            format.avatar_carried.keys().map(String::as_str),
            &["accountID.hi", "accountID.lo", "expLevel", "name", "arena", "npc"],
        );
        self.only_fields(avatar, &field, &known)?;
        self.put(
            "battle.avatarN.accountID.hi/lo",
            format!(
                "consumed: names the side of a command; the low word is the player's word that \
                 joins its deck shuffle's draw{}",
                if format.account_high_optional {
                    "; a high word left out is 0, as the side's commands give it"
                } else {
                    ""
                }
            ),
        );
        self.put("battle.avatarN.name", "carried: presentation");
        self.put("battle.avatarN.arena", AVATAR_ARENA_CARRIED);
        for (name, what) in &format.avatar_carried {
            self.put(format!("battle.avatarN.{name}"), format!("carried: {what}"));
        }
        let high = if format.account_high_optional && !avatar.has("accountID.hi") {
            0
        } else {
            required(avatar, "accountID.hi")?.as_int()
        };
        Ok([high, required(avatar, "accountID.lo")?.as_int()])
    }

    fn arena(&mut self, id: i32, field: &str) -> Scenario<Option<String>> {
        if !self.tables.table_names().iter().any(|name| name == ARENAS) {
            self.refuse(
                format!(
                    "a player's arena, which the tables of data version {} cannot name: they hold \
                     no {ARENAS} table",
                    self.tables.version()
                ),
                format!("{field}={id}"),
            )?;
            return Ok(None);
        }
        let tables = Arc::clone(&self.tables);
        let arenas = tables.table(ARENAS)?;
        if (id / IDS_PER_TABLE).to_string() == arenas.id() {
            for row in arenas.rows() {
                if row.index() == id % IDS_PER_TABLE {
                    return Ok(Some(row.name().to_owned()));
                }
            }
        }
        self.refuse(
            format!("a player's arena that is no row of the {ARENAS} table"),
            format!("{field}={id}"),
        )?;
        Ok(None)
    }

    pub(super) fn tournament_level_index(&self, card: &GameRow) -> Scenario<i32> {
        let rarity = self.tables.table("rarities")?.row(&card.string("Rarity")?)?;
        Ok(rarity.int_value(TOURNAMENT_LEVEL_INDEX)?)
    }

    pub(super) fn level(&self, level_index: i32, card: &GameRow) -> Scenario<i32> {
        let rarity = self.tables.table("rarities")?.row(&card.string("Rarity")?)?;
        Ok(level_index + rarity.int_value("RelativeLevel")? + 1)
    }

    /// translate's mappings of the deck cards' fields, put after both decks are read.
    pub(super) fn put_deck_mappings(&mut self, format: &ReplayFormat) {
        self.put(
            "battle.deckN.sp[i].d",
            "consumed: the card row, table id times a million plus row index; the deck's order kept",
        );
        let level = if self.friendly_level > 0 {
            DECK_LEVEL_UNDER_FRIENDLY.to_owned()
        } else {
            format!(
                "consumed: the card's level index, plus its rarity's RelativeLevel, plus 1; absent \
                 is level index 0, as the game reads it{}",
                if format.ladder_events {
                    "; below the card level minimum the battle's deck holds it at the minimum"
                } else {
                    ""
                }
            )
        };
        self.put("battle.deckN.sp[i].l", level);
        self.put(
            "battle.deckN.sp[i].el",
            "consumed: the deck card's slot flags, bit 0 the deck's evolution slot and bit 1 its \
             hero slot, Standard1v1Battle.startLadderMatch's slots; absent is 0, and any other bit \
             is unsupported",
        );
        for field in &format.card_carried {
            self.put(
                format!("battle.deckN.sp[i].{field}"),
                "carried: the card's cosmetics, no battle input",
            );
        }
        for field in &format.deck_carried {
            self.put(format!("battle.deckN.{field}"), "carried: no battle input");
        }
    }
}
