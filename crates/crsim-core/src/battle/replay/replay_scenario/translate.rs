//! ReplayScenario.translate: the root and battle fields, each side's deck, and the commands.

use std::sync::Arc;

use crsim_tables::JNode;

use super::constants::*;
use super::doc_17_456;
use super::plays::Decks;
use super::{ReplayScenario, ReplayScenarioRefusal, required, with};
use crate::battle::replay::npc_battle::NpcBattle;
use crate::battle::replay::replay_capture;
use crate::battle::replay::replay_format;
use crate::battle::replay::scenario_plan::ScenarioPlan;
use crate::battle::replay::scenario_error::{Scenario, ScenarioError};
use crate::battle::data::client_17_456;
use crate::battle::data::failure::Failure;
use crate::battle::unit::standard1v1_battle::Towers;

impl ReplayScenario {
    /// The scenario's plan, or the first refusal (every refusal, in a survey).
    pub(super) fn translate_unredacted(&mut self, scenario: JNode<'_>) -> Scenario<ScenarioPlan> {
        let Some(format) = self.format else {
            return Err(ScenarioError::unsupported(
                format!(
                    "a generated case of data version {}, whose generated cases' fields no \
                     recorded battle has established",
                    self.tables.version()
                ),
                format!("the scenario shape {}", self.shape.id()),
            ));
        };
        let tables = Arc::clone(&self.tables);
        self.capture(scenario)?;
        let seed = required(scenario, "rndSeed")?.as_int();
        self.put("rndSeed", "consumed: BattleWorld.seed, the battle stream's seed");
        self.put("time", "carried: the replay's wall clock, no battle input");
        if scenario.has("endTick") {
            self.put(
                "endTick",
                "carried: the replay's last tick, where a viewer stops; no battle input",
            );
        }
        if format.events {
            self.events(scenario)?;
        } else {
            self.pin(scenario, "evt", "[]")?;
        }
        for (field, value) in &format.root_pins {
            if field == doc_17_456::INPUT_SUMMARY {
                self.input_summary(scenario)?;
                continue;
            }
            self.pin(scenario, field, value)?;
        }
        let root = with(
            format.root_pins.keys().map(String::as_str),
            &["rndSeed", "time", "endTick", "battle", "cmd", "evt", replay_capture::FIELD],
        );
        self.only_fields(scenario, "$", &root)?;
        let battle = required(scenario, "battle")?;
        self.seat_players(battle)?;
        let beyond = self.battle_fields_beyond_the_pins();
        let inner = with(
            beyond
                .iter()
                .map(String::as_str)
                .chain(self.team_fields().iter().copied())
                .chain(Self::clan_war_fields(battle).iter().copied())
                .chain(Self::tournament_fields(battle).iter().copied()),
            &[
                "gmt", "plt", "t1s", "t2s", "gamemode", "hm", "lvlcap", "stp", "trail", "te",
                "tps", "arena", "deck0", "avatar0", "deck1", "avatar1", "location", "hbd",
            ],
        );
        let known = with(format.battle_pins.keys().map(String::as_str), &inner);
        self.only_fields(battle, "battle", &known)?;
        let mut mode_header = self.game_mode(battle)?;
        self.location(battle)?;
        let event = if format.ladder_events { battle.get(replay_format::EVENT_FIELD) } else { None };
        if let Some(event) = event {
            mode_header = self.event_header(battle, event)?;
        } else if Self::clan_war(battle) {
            mode_header = self.clan_war_header(battle, mode_header)?;
        }
        if self.team_vs_team() {
            mode_header.insert("plt".to_owned(), super::teams::TEAM_PLAYER_TYPE.to_string());
        }
        for field in ["gmt", "plt", "tps"] {
            let value = mode_header.get(field).map_or("1", String::as_str).to_owned();
            self.pin(battle, field, &value)?;
        }
        for field in ["t1s", "t2s", "lvlcap", "stp"] {
            if self.carries_team_score(battle, field)? {
                continue;
            }
            let value = mode_header.get(field).map_or("0", String::as_str).to_owned();
            self.pin(battle, field, &value)?;
        }
        self.host_match(battle)?;
        if event.is_none() {
            let trail = mode_header.get("trail").cloned().unwrap_or_else(|| "null".to_owned());
            self.pin(battle, "trail", &trail)?;
            let te = mode_header.get("te").map_or("-1", String::as_str).to_owned();
            self.pin(battle, "te", &te)?;
        } else {
            required(battle, "trail")?;
            self.put("trail", TRAIL_UNDER_EVENT);
            let te = mode_header.get("te").cloned().unwrap_or_else(|| "null".to_owned());
            self.pin(battle, "te", &te)?;
        }
        required(battle, "arena")?;
        self.put("battle.arena", ARENA_CARRIED);
        for (field, value) in &format.battle_pins {
            self.pin(battle, field, value)?;
        }
        for (field, what) in &format.battle_carried {
            self.put(format!("battle.{field}"), format!("carried: {what}"));
        }
        self.read_best_of_mode()?;
        let player_data_choices = self.player_data(battle)?;
        let npc = if format.npc_battles {
            NpcBattle::new(&tables, &mut self.mapping, &mut self.refusals).read(battle)?
        } else {
            None
        };
        let mut decks: Vec<Vec<String>> = Vec::new();
        let mut deck_levels: Vec<Vec<i32>> = Vec::new();
        let mut slot_flags: Vec<Vec<i32>> = Vec::new();
        let mut accounts: Vec<[i32; 2]> = Vec::new();
        let mut arenas: Vec<Option<String>> = Vec::new();
        let (mut towers, mut deck_towers): (Vec<Towers>, Vec<Vec<Towers>>) = (Vec::new(), Vec::new());
        let deck_fields = with(format.deck_carried.iter().map(String::as_str), &["sp", "sc"]);
        let card_fields = with(format.card_carried.iter().map(String::as_str), &["d", "l", "el"]);
        let drafts = self.records.game_mode_drafts(&self.played_mode)?;
        for side in 0..self.players as i32 {
            let deck = required(battle, &format!("deck{side}"))?;
            if let Some(npc) = npc.as_ref().filter(|npc| npc.side == side) {
                decks.push(npc.cards.clone());
                deck_levels.push(npc.levels.clone());
                slot_flags.push(vec![0; npc.cards.len()]);
                towers.push(Towers {
                    spawn_group: npc.towers.clone(),
                    king_level: self.king_level(side),
                    level: npc.tower_level,
                });
                self.only_fields(deck, &format!("battle.deck{side}"), &deck_fields)?;
                let avatar = required(battle, &format!("avatar{side}"))?;
                accounts.push(self.avatar(avatar, side, &mut arenas)?);
                continue;
            }
            let mut names = Vec::new();
            let mut levels = Vec::new();
            let mut slots = Vec::new();
            let sp = format!("battle.deck{side}.sp");
            for entry in required(deck, "sp")?.elements() {
                // native 061940: a draft deck's first deal skips empty slots; a best-of deck keeps their place
                // 17.456 collection decks: an empty slot keeps its place, never dealt (natives 075304, 080133)
                let empty_kept = self.best_of || (!drafts && client_17_456::plays(self.tables.version()));
                if (drafts || empty_kept) && !entry.has("d") {
                    self.only_fields(entry, &sp, &card_fields)?;
                    if empty_kept {
                        names.push(String::new());
                        levels.push(0);
                        slots.push(0);
                    }
                    continue;
                }
                let card = self.card_row(&tables, required(entry, "d")?.as_int(), &sp)?;
                names.push(card.name().to_owned());
                let level_index = if self.friendly_level > 0 {
                    self.tournament_level_index(card)?
                } else {
                    deck_level_index(entry)
                };
                levels.push(self.level(level_index, card)?);
                let at = format!("{sp}[{}]", slots.len());
                slots.push(self.slot_flags(entry, &at)?);
                self.only_fields(entry, &sp, &card_fields)?;
            }
            decks.push(names);
            deck_levels.push(levels);
            slot_flags.push(slots);
            towers.push(self.side_towers(deck, side, &mut deck_towers)?);
            self.only_fields(deck, &format!("battle.deck{side}"), &deck_fields)?;
            let avatar = required(battle, &format!("avatar{side}"))?;
            accounts.push(self.avatar(avatar, side, &mut arenas)?);
        }
        let (mut draft_ticks, mut draft_deal_order, mut own_decks) = (0, Vec::new(), Vec::new());
        let mut draft_draws = Vec::new();
        (self.drafted, self.augment_selections) = (None, Vec::new());
        if drafts {
            let picks = self.records.game_mode_picks(&self.played_mode)?;
            let (phase, drafted) =
                if picks { self.read_pick(scenario, &accounts)? } else { self.read_draft(scenario, &accounts)? };
            draft_ticks = phase;
            if let Some(drafted) = drafted {
                own_decks = std::mem::replace(&mut decks, drafted.names);
                (deck_levels, slot_flags) = (drafted.levels, drafted.slot_flags);
                (draft_deal_order, draft_draws) = (drafted.deal_order, drafted.draws);
                self.drafted = Some(if picks { super::pick::PICK } else { super::draft::DRAFT_PICK });
            } else if decks.iter().any(|d| d.len() != super::draft::DECK_SIZE) {
                self.refuse("a draft with no picks whose own deck has empty slots", "battle.deck.sp[].d")?;
            }
        }
        let mut minimum = 0;
        if self.friendly_level > 0 {
            self.put(replay_format::CARD_LEVEL_MIN_FIELD, CARD_LEVEL_MIN_UNDER_FRIENDLY);
        } else if format.ladder_events {
            minimum = self.card_level_minimum(battle)?;
        }
        if npc.is_some() && minimum != 0 {
            self.refuse(
                "a card level minimum in an NPC battle, whose raise of the NPC's deck is not \
                 established",
                format!("{}={minimum}", replay_format::CARD_LEVEL_MIN_FIELD),
            )?;
        }
        let mut raised_levels: Vec<Vec<i32>> = Vec::new();
        for levels in &deck_levels {
            let mut raised = levels.clone();
            for level in raised.iter_mut() {
                *level = if minimum >= 1 { (*level).max(minimum) } else { *level };
            }
            raised_levels.push(raised);
        }
        self.put_deck_mappings(format);
        if Self::shared_account(&accounts) {
            self.refuse(
                "two sides of one account, whose commands name no side",
                "battle.avatarN.accountID",
            )?;
        }
        let mut plays = Vec::new();
        let mut abilities = Vec::new();
        let read = Decks {
            decks: &decks,
            deck_levels: &deck_levels,
            raised_levels: &raised_levels,
            slot_flags: &slot_flags,
            accounts: &accounts,
        };
        for (index, command) in required(scenario, "cmd")?.elements().enumerate() {
            let index = index as i32;
            let result = self.command(command, index, &read, &mut plays, &mut abilities);
            match result {
                Ok(()) => {}
                Err(ScenarioError::Unsupported(e)) => match &mut self.refusals.0 {
                    None => return Err(ScenarioError::Unsupported(e)),
                    Some(found) => found.push(ReplayScenarioRefusal {
                        feature: e.feature,
                        input: e.input,
                    }),
                },
                Err(ScenarioError::Failure(Failure::Argument(message))) => {
                    match &mut self.refusals.0 {
                        None => return Err(ScenarioError::argument(message)),
                        Some(found) => found.push(ReplayScenarioRefusal {
                            feature: message,
                            input: format!("cmd[{index}]"),
                        }),
                    }
                }
                Err(other) => return Err(other),
            }
        }
        if draft_ticks > 0 {
            super::draft::after_the_draft(&mut plays, &mut abilities, draft_ticks);
        }
        self.put_command_mappings(format);
        let excluded = if self.excluded_evolutions.is_empty() {
            vec![Vec::new(); self.players]
        } else {
            self.excluded_evolutions.clone()
        };
        let hidden = self.hidden_side(scenario, npc.as_ref())?;
        let mut plan = ScenarioPlan::new(
            seed,
            self.mode_towers(towers)?,
            decks,
            deck_levels,
            slot_flags,
            accounts,
            arenas,
            player_data_choices,
            plays,
            abilities,
            minimum,
            excluded,
            hidden,
            self.played_mode.clone(),
        )?;
        plan.clan_war = Self::clan_war(battle);
        plan.draft_ticks = draft_ticks;
        plan.draft_deal_order = draft_deal_order;
        plan.draft_draws = draft_draws;
        (plan.own_decks, plan.augment_selections) = (own_decks, self.take_augment_selections(draft_ticks));
        plan.best_of = self.best_of_plan(scenario, &plan.accounts, &plan.decks, deck_towers)?;
        Ok(plan)
    }
}

fn deck_level_index(entry: JNode<'_>) -> i32 {
    entry.get("l").map_or(0, JNode::as_int)
}
