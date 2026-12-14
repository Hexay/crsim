//! ReplayScenario's battle header: the game mode and the header it pins, an event's header, the
//! card level minimum and the location.

use std::sync::Arc;

use crsim_tables::JNode;

use super::constants::*;
use super::level_cap::COMPETITIVE_LEAGUES;
use super::{ReplayScenario, required};
use crate::battle::data::client_17_456;
use crate::battle::replay::json_text::{json_text, json_text_or_null};
use crate::battle::replay::mode_gate;
use crate::battle::replay::npc_battle;
use crate::battle::replay::replay_format;
use crate::battle::replay::scenario_error::{Scenario, ScenarioError};

impl ReplayScenario {
    /// `gameMode`: Ladder, or a row ModeGate finds equal to it, with the header its card level
    /// adjustment pins; sets `played_mode` and, under Friendly, `friendly_level`.
    pub(super) fn game_mode(&mut self, battle: JNode<'_>) -> Scenario<Header> {
        let format = self.format();
        (self.friendly_level, self.level_cap) = (0, [0, 0]);
        let tables = Arc::clone(&self.tables);
        let mode = self.row(&tables, required(battle, "gamemode")?.as_int(), "battle.gamemode")?;
        let input = format!("battle.gamemode={}", json_text_or_null(battle.get("gamemode")));
        self.played_mode = mode.name().to_owned();
        self.put(
            "battle.gamemode",
            format!(
                "consumed: the game mode row, {LADDER_GAME_MODE} or one equal to it in every \
                 column the battle reads, whose timeline the match plays; the header is pinned by \
                 its card level adjustment: {LADDER_LEVELS} as Ladder's, {TOURNAMENT} as Path of \
                 Legends' (at gmt 2 a tournament's, lvlcap carried), {FRIENDLY} under an event with \
                 tps {} (or, with tps {}, one of the (gmt, te \
                 is the event's id) {:?}, te -1 otherwise), or {FRIENDLY} with no event at a gmt of \
                 {:?} with tps 1, its trail and te carried",
                FRIENDLY_EVENT_TPS.join(" or "),
                FRIENDLY_EVENT_PLAIN_TPS.join(" or "),
                FRIENDLY_EVENT_PLAIN_GMTS,
                FRIENDLY_PLAIN_GMTS
            ),
        );
        if mode.name() == LADDER_GAME_MODE {
            let event_like = client_17_456::plays(tables.version())
                && !battle.has(replay_format::EVENT_FIELD)
                && battle.path("gmt").as_text() == replay_format::EVENT_GAME_MODE_TYPE;
            return Ok(if event_like { eventless_header(battle) } else { ladder_header() });
        }
        for feature in mode_gate::battle_differences(&tables, mode, self.team_vs_team())? {
            self.refuse(feature, input.clone())?;
        }
        if mode.name() == npc_battle::TRAINING {
            if !format.npc_battles {
                self.refuse(
                    format!("the game mode {} in a format that reads no NPC battle", mode.name()),
                    input,
                )?;
            }
            return Ok(training_header());
        }
        let adjustment = mode.string(CARD_LEVEL_ADJUSTMENT)?;
        match adjustment.as_str() {
            // Its header is its event's (event_header); without one, Ladder's lvlcap pin refuses it.
            LADDER_LEVELS | COMPETITIVE_LEAGUES => Ok(ladder_header()),
            TOURNAMENT if battle.path("gmt").as_text() == TOURNAMENT_GMT => self.tournament_header(battle),
            TOURNAMENT => Ok(path_of_legends_header()),
            FRIENDLY => {
                let has_event = format.ladder_events && battle.has(replay_format::EVENT_FIELD);
                let plain = friendly_plain_header(
                    &battle.path("gmt").as_text(),
                    &battle.path("trail").as_text(),
                    &battle.path("te").as_text(),
                );
                if !has_event && plain.is_none() {
                    self.refuse(
                        format!(
                            "the game mode {} without an event, whose header is not established",
                            mode.name()
                        ),
                        input,
                    )?;
                }
                self.friendly_level = self.friendly_level()?;
                let mut plain = plain;
                if let Some(header) = plain.as_mut() {
                    self.friendly_tournament_cap(battle, header);
                    carry_scores(battle, header);
                }
                if !has_event && battle.path("gmt").as_text() == TOURNAMENT_GMT {
                    for field in TOURNAMENT_ID_FIELDS.iter().filter(|f| battle.has(f)) {
                        self.put(format!("battle.{field}"), TOURNAMENT_ID_CARRIED);
                    }
                }
                Ok(plain.filter(|_| !has_event).unwrap_or_else(ladder_header))
            }
            _ => {
                self.refuse(
                    format!(
                        "the game mode {} under the card level adjustment {adjustment}, whose \
                         levels are not established",
                        mode.name()
                    ),
                    input,
                )?;
                // A survey reads on with the Ladder header.
                Ok(ladder_header())
            }
        }
    }

    /// A gmt 2 battle's tournament id fields, which the header carries; none for any other gmt.
    pub(super) fn tournament_fields(battle: JNode<'_>) -> &'static [&'static str] {
        if battle.path("gmt").as_text() == TOURNAMENT_GMT { &TOURNAMENT_ID_FIELDS } else { &[] }
    }

    pub(super) fn friendly_level(&self) -> Scenario<i32> {
        let exp_level = self.records.global_number(TOURNAMENT_MAX_EXP_LEVEL)?;
        for row in self.tables.table(EXP_LEVELS)?.rows() {
            if row.index() == exp_level - 1 {
                return Ok(row.int_value("SummonerLevel")?);
            }
        }
        Err(ScenarioError::unsupported(
            format!("the exp level {exp_level} the global {TOURNAMENT_MAX_EXP_LEVEL} names"),
            format!("tables.{EXP_LEVELS}"),
        ))
    }

    /// hm: libg decodes it into the battle setup (+0x58, 0xfdf5f8), and no battle code reads it.
    pub(super) fn host_match(&mut self, battle: JNode<'_>) -> Scenario<()> {
        if client_17_456::plays(self.tables.version()) && required(battle, "hm")?.is_boolean() {
            self.put("hm", "carried: a flag of the battle setup no battle code reads (no battle input)");
            return Ok(());
        }
        self.pin(battle, "hm", "false")
    }

    pub(super) fn battle_fields_beyond_the_pins(&self) -> Vec<String> {
        let format = self.format();
        let mut fields: Vec<String> = format.battle_carried.keys().cloned().collect();
        if format.ladder_events {
            fields.push(replay_format::EVENT_FIELD.to_owned());
            fields.push(replay_format::CARD_LEVEL_MIN_FIELD.to_owned());
        }
        if format.npc_battles {
            fields.push(replay_format::NPC_FIELD.to_owned());
            fields.push(replay_format::NPC_FLAG_FIELD.to_owned());
        }
        fields
    }

    pub(super) fn event_header(&mut self, battle: JNode<'_>, event: JNode<'_>) -> Scenario<Header> {
        let tables = Arc::clone(&self.tables);
        let mode = self.row(&tables, required(battle, "gamemode")?.as_int(), "battle.gamemode")?;
        let adjustment = mode.string(CARD_LEVEL_ADJUSTMENT)?;
        let friendly = adjustment == FRIENDLY;
        let leagues = adjustment == COMPETITIVE_LEAGUES;
        let gamemode = json_text_or_null(battle.get("gamemode"));
        if mode.name() == npc_battle::TRAINING || !(friendly || leagues || adjustment == LADDER_LEVELS) {
            self.refuse(
                format!(
                    "the game mode {} under an event, whose header there is not established",
                    mode.name()
                ),
                format!("battle.gamemode={gamemode}"),
            )?;
        }
        let deck_selection = mode.string(DECK_SELECTION)?;
        let verified = mode_gate::VERIFIED_PREDEFINED_DECKS.contains(&mode.name())
            || mode_gate::verified_draft(mode)
            || mode_gate::verified_pick(mode)
            || mode_gate::verified_best_of(mode);
        if deck_selection != COLLECTION && deck_selection != EVENT_DECK && !verified {
            self.refuse(
                format!(
                    "an event on a game mode whose deck selection is {deck_selection}, whose draft \
                     reads the event"
                ),
                format!("battle.gamemode={gamemode}"),
            )?;
        }
        let id = event.get("id");
        if !event.is_object() || id.is_none_or(|id| !id.is_int()) {
            self.refuse(
                "an event with no id",
                format!("battle.{}={}", replay_format::EVENT_FIELD, json_text(event)),
            )?;
        }
        self.put(format!("battle.{}", replay_format::EVENT_FIELD), EVENT_CARRIED);
        let mut header = ladder_header();
        header.insert("gmt".to_owned(), replay_format::EVENT_GAME_MODE_TYPE.to_owned());
        header.insert(
            "te".to_owned(),
            id.map_or_else(|| "an event id".to_owned(), json_text),
        );
        let gmt = battle.path("gmt").as_text();
        if let Some(&(gmt, te_is_event)) = FRIENDLY_EVENT_PLAIN_GMTS.iter().find(|(g, _)| friendly && *g == gmt) {
            header.insert("gmt".to_owned(), gmt.to_owned());
            if !te_is_event {
                header.insert("te".to_owned(), "-1".to_owned());
            }
            let tps = battle.path("tps").as_text();
            if FRIENDLY_EVENT_PLAIN_TPS.contains(&tps.as_str()) {
                header.insert("tps".to_owned(), tps);
            }
            carry_scores(battle, &mut header);
        } else if friendly && self.team_vs_team() {
            let tps = battle.path("tps").as_text();
            if !TEAM_FRIENDLY_EVENT_TPS.contains(&tps.as_str()) {
                self.refuse(
                    format!("a TeamVsTeam event with tps {tps}, not one of {TEAM_FRIENDLY_EVENT_TPS:?}"),
                    format!("battle.tps={tps}"),
                )?;
            }
            header.insert("tps".to_owned(), tps);
        } else if friendly {
            let tps = battle.path("tps").as_text();
            let pinned = if FRIENDLY_EVENT_TPS.contains(&tps.as_str()) { tps } else { FRIENDLY_EVENT_TPS[0].to_owned() };
            header.insert("tps".to_owned(), pinned);
        } else if leagues {
            self.competitive_leagues_header(battle, &mut header)?;
        }
        Ok(header)
    }

    pub(super) fn card_level_minimum(&mut self, battle: JNode<'_>) -> Scenario<i32> {
        let minimum = required(battle, replay_format::CARD_LEVEL_MIN_FIELD)?;
        let input = format!("{}={}", replay_format::CARD_LEVEL_MIN_FIELD, json_text(minimum));
        self.put(replay_format::CARD_LEVEL_MIN_FIELD, CARD_LEVEL_MIN_READ);
        if !minimum.is_int() || minimum.as_int() < 0 {
            self.refuse("a card level minimum that is not a level", input)?;
            return Ok(0);
        }
        let tables = Arc::clone(&self.tables);
        for table in [RARITIES, SUPPORT_RARITIES] {
            for rarity in tables.table(table)?.rows() {
                let top = rarity.int_value("LevelCount")? + rarity.int_value("RelativeLevel")?;
                if minimum.as_int() > top {
                    self.refuse(
                        format!(
                            "a card level minimum above level {top}, the top level of the rarity \
                             {} of {table}, which would raise a level index past its levels",
                            rarity.name()
                        ),
                        input,
                    )?;
                    return Ok(0);
                }
            }
        }
        Ok(minimum.as_int())
    }
}

/// gmt 16 on the Ladder row with no event: every libg test of gmt in the battle (0xfdfd10..0xfdfefc) puts 16
/// with 1, apart from the arena it carries; its trail and te are carried.
fn eventless_header(battle: JNode<'_>) -> Header {
    let mut header = ladder_header();
    for field in ["gmt", "trail", "te"] {
        header.insert(field.to_owned(), battle.path(field).as_text());
    }
    header
}

/// A gmt 19 Friendly battle's t1s = t2s, with or without an event (FRIENDLY_EVENT_SCORES); t2s is pinned to
/// t1s's value, so an unequal pair refuses by name.
fn carry_scores(battle: JNode<'_>, header: &mut Header) {
    let t1s = battle.path("t1s").as_text();
    if battle.path("gmt").as_text() == FRIENDLY_EVENT_SCORED_GMT && FRIENDLY_EVENT_SCORES.contains(&t1s.as_str()) {
        header.insert("t1s".to_owned(), t1s.clone());
        header.insert("t2s".to_owned(), t1s);
    }
}
