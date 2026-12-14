// Native-derived.
//! A Draft battle's commands. The replay's ticks count the draft phase, so each command runs that
//! much earlier, one that would run inside the draft never does, and the rest are numbered anew in
//! their order. The draft ends 2 ticks after the last pick lands, a missed one given at the deadline
//! (`DraftRules`). A replay with pick commands takes the cards its picks choose from the offers drawn
//! from the seed (`draft_offers`). One with none drafts every pick missed when its event names a
//! DraftDeck (natives 154248, 155217), else keeps the replay's decks (crafted 115841, 130338, 130615).

use std::sync::Arc;

use crsim_tables::JNode;
use crsim_tables::battle::data::game_row::GameRow;
use crsim_tables::battle::data::game_tables::GameTables;

use super::constants::*;
use super::draft_offers::{self, CARD_TABLES};
use super::plays::given_tick;
use super::{ReplayScenario, required};
use crate::battle::data::battle_records::DraftRules;
use crate::battle::replay::scenario_plan::{Ability, Play};
use crate::battle::replay::scenario_error::{Scenario, ScenarioError};

/// 16.635's draft pick command {idx, choice}: the walked Draft replays' only command besides plays.
pub(super) const DRAFT_PICK: i32 = 89;
/// The draft ends this many ticks after the last pick's t2 (native 144506, 150635, 151825).
const AFTER_LAST_PICK: i32 = 2;
/// A pick lands this many ticks after it is given: every walked pick's t2 - t.
const PICK_DELAY: i32 = 20;
/// The choice a missed pick takes (16/16 walked missed picks).
const MISSED_CHOICE: i32 = 0;
pub(super) const DECK_SIZE: usize = 8;

/// The drafted decks as translate reads decks: card names, levels and slot flags per side.
pub(super) struct Drafted {
    pub names: Vec<Vec<String>>,
    pub levels: Vec<Vec<i32>>,
    pub slot_flags: Vec<Vec<i32>>,
    /// The re-deal's order: side order, the sides completing last (last pick's t2) at the end.
    pub deal_order: Vec<usize>,
    /// The bounds of the battle random's draws the draft phase makes before the re-deal (pick.rs).
    pub draws: Vec<i32>,
}

impl ReplayScenario {
    /// The draft phase's ticks and, when the replay holds picks, the drafted decks. A side's picks
    /// are its first ones in order; those it never made are given from the deadline on, each one
    /// PICK_DELAY after the one before, and its draft completes with the last.
    pub(super) fn read_draft(&mut self, scenario: JNode<'_>, accounts: &[[i32; 2]]) -> Scenario<(i32, Option<Drafted>)> {
        let rules = self.records.game_mode_draft_rules(&self.played_mode)?.expect("a drafting row");
        let offered = draft_offers::choices(rules.competitive) as i32;
        let mut picks: Vec<Vec<i32>> = vec![Vec::new(); accounts.len()];
        let mut chosen: Vec<Vec<i32>> = vec![Vec::new(); accounts.len()];
        let mut done = vec![0; accounts.len()];
        for (index, command) in required(scenario, "cmd")?.elements().enumerate() {
            if required(command, "ct")?.as_int() != DRAFT_PICK {
                continue;
            }
            let field = format!("cmd[{index}]");
            let body = required(command, "c")?;
            self.only_fields(command, &field, &["ct", "c"])?;
            self.only_fields(body, &format!("{field}.c"), &["t", "t2", "idHi", "idLo", "idx", "choice"])?;
            given_tick(body, index as i32)?;
            let side = super::plays::side(body, &field, accounts)? as usize;
            picks[side].push(required(body, "idx")?.as_int());
            let choice = required(body, "choice")?.as_int();
            if !(0..offered).contains(&choice) {
                self.refuse(format!("a draft pick of choice {choice}, beyond the {offered} offered"), format!("{field}.c.choice"))?;
            }
            chosen[side].push(choice);
            let t2 = required(body, "t2")?.as_int();
            done[side] = done[side].max(t2);
        }
        let mut completed = Vec::new();
        for (side, given) in picks.iter().enumerate() {
            let missed = rules.picks - given.len() as i32;
            if missed < 0 || !given.iter().copied().eq(0..given.len() as i32) {
                self.refuse(
                    format!("a draft in which side {side}'s picks are not its first ones of {} in order", rules.picks),
                    "cmd[].ct=89",
                )?;
            }
            completed.push(if missed > 0 { rules.deadline + PICK_DELAY * missed } else { done[side] });
        }
        let phase = completed.iter().copied().max().unwrap_or(0) + AFTER_LAST_PICK;
        if picks.iter().all(Vec::is_empty) && event_draft_deck(scenario).is_none() {
            return Ok((phase, None));
        }
        self.put(
            "cmd[].ct=89",
            "consumed: a draft pick {idx, choice} of the offers drawn from rndSeed; a pick a side never \
             made is given at the draft's deadline, one per 20 ticks, as choice 0; the draft ends 2 ticks \
             after the last pick lands; the first deal reads the replay's decks, and the first step \
             re-deals the drafted ones, the sides in the order their drafts completed",
        );
        let Some(mut drafted) = self.drafted_decks(scenario, accounts, &rules, &chosen)? else {
            return Ok((phase, None));
        };
        // Native-derived (2v2 draft crafts DV1-DV4).
        // Side order, the sides whose draft completed last at the end: 2v2's 0,1,3,2 / 0,2,3,1 / 0,1,2,3.
        let last = completed.iter().copied().max().unwrap_or(0);
        drafted.deal_order = (0..accounts.len()).collect();
        drafted.deal_order.sort_by_key(|&side| (completed[side] == last, side));
        Ok((phase, Some(drafted)))
    }

    /// Each side's deck from the offers: round k's pick at slot k, and under Draft the card it left at
    /// the opponent's slot 7 - k. Every play must name the card its slot holds. None when a survey
    /// refused the offers.
    fn drafted_decks(
        &mut self,
        scenario: JNode<'_>,
        accounts: &[[i32; 2]],
        rules: &DraftRules,
        chosen: &[Vec<i32>],
    ) -> Scenario<Option<Drafted>> {
        let tables = Arc::clone(&self.tables);
        if accounts.len() != 2 && accounts.len() != 4 {
            self.refuse(format!("a draft of {} players, whose offers are not established", accounts.len()), "battle")?;
            return Ok(None);
        }
        let seed = required(scenario, "rndSeed")?.as_int();
        let event_deck = event_draft_deck(scenario);
        let touchdown = self.records.game_mode_target_touchdowns(&self.played_mode)? != 0;
        let row = draft_offers::deck_row(event_deck.as_deref(), rules.competitive, touchdown);
        let mut names = vec![vec![String::new(); DECK_SIZE]; accounts.len()];
        // Native-derived (2v2 draft).
        // 2v2: sides 2/3 draw again from the seed, a fresh random, without sides 0/1's offers.
        let mut drawn: Vec<String> = Vec::new();
        for pair in 0..accounts.len() / 2 {
            let offers = match draft_offers::draw(&tables, rules.competitive, row, seed, &drawn) {
                Ok(offers) => offers,
                Err(ScenarioError::Unsupported(e)) => {
                    self.refuse(e.feature, e.input)?;
                    return Ok(None);
                }
                Err(other) => return Err(other),
            };
            for local in 0..2 {
                let side = 2 * pair + local;
                for round in 0..rules.picks as usize {
                    let choice = chosen[side].get(round).copied().unwrap_or(MISSED_CHOICE) as usize;
                    names[side][round] = draft_offers::offer(&offers, rules.competitive, local, round, choice).to_owned();
                    if !rules.competitive {
                        let left = draft_offers::offer(&offers, false, local, round, 1 - choice).to_owned();
                        names[side ^ 1][DECK_SIZE - 1 - round] = left;
                    }
                }
            }
            drawn.extend(offers);
        }
        self.check_drafted_plays(scenario, accounts, &names)?;
        Ok(Some(self.drafted_levels(names)?))
    }

    /// Drafted decks with their levels (the tournament level a Friendly row plays) and no slot flags.
    pub(super) fn drafted_levels(&self, names: Vec<Vec<String>>) -> Scenario<Drafted> {
        let tables = Arc::clone(&self.tables);
        let mut out =
            Drafted { names: Vec::new(), levels: Vec::new(), slot_flags: Vec::new(), deal_order: Vec::new(), draws: Vec::new() };
        for deck in names {
            let mut levels = Vec::new();
            for name in &deck {
                let card = card_named(&tables, name)?;
                let index = self.tournament_level_index(card)?;
                levels.push(self.level(index, card)?);
            }
            out.names.push(deck);
            out.levels.push(levels);
            out.slot_flags.push(vec![0; DECK_SIZE]);
        }
        Ok(out)
    }

    /// Every play's card is the one its drafted slot (`item index - 1`) holds.
    pub(super) fn check_drafted_plays(&mut self, scenario: JNode<'_>, accounts: &[[i32; 2]], decks: &[Vec<String>]) -> Scenario<()> {
        let tables = Arc::clone(&self.tables);
        let play = self.command_types.as_ref().map_or(-1, |c| c.play);
        for (index, command) in required(scenario, "cmd")?.elements().enumerate() {
            if required(command, "ct")?.as_int() != play {
                continue;
            }
            let field = format!("cmd[{index}]");
            let body = required(command, "c")?;
            let side = super::plays::side(body, &field, accounts)? as usize;
            let item = required(body, "sel")?;
            let os = required(item, "os")?.as_int();
            if self.augments()? && self.find(os)?.is_none() {
                continue; // an augmented play: augment.rs reads its slot
            }
            let card = self.card_row(&tables, os, "cmd[].c.sel.os")?;
            let slot = (ushr(required(item, "pd")?.as_int(), ITEM_INDEX_SHIFT) & ITEM_INDEX_MASK) as usize;
            if !(1..=DECK_SIZE).contains(&slot) || decks[side][slot - 1] != card.name() {
                self.refuse("a play naming a card its drafted slot does not hold", format!("{field}.c.sel.pd"))?;
            }
        }
        Ok(())
    }
}

/// The DraftDeck the battle's event names in its json text, if any.
fn event_draft_deck(scenario: JNode<'_>) -> Option<String> {
    let text = scenario.path("battle").path("event").path("json").as_text();
    let json: serde_json::Value = serde_json::from_str(&text).ok()?;
    json.get(EVENT_DRAFT_DECK)?.as_str().map(str::to_owned)
}
const EVENT_DRAFT_DECK: &str = "DraftDeck";

/// A drafted card's row, by the name a draft set lists.
pub(super) fn card_named<'t>(tables: &'t GameTables, name: &str) -> Scenario<&'t GameRow> {
    for table in CARD_TABLES {
        let table = tables.table(table)?;
        if table.has(name) {
            return Ok(table.row(name)?);
        }
    }
    Err(ScenarioError::unsupported(format!("the drafted card {name}, which no card table holds"), "rndSeed"))
}

pub(super) fn after_the_draft(plays: &mut Vec<Play>, abilities: &mut Vec<Ability>, phase: i32) {
    for p in plays.iter_mut() {
        p.given_tick -= phase;
        p.run_tick -= phase;
    }
    for a in abilities.iter_mut() {
        a.given_tick -= phase;
        a.run_tick -= phase;
    }
    plays.retain(|p| p.run_tick >= 0);
    abilities.retain(|a| a.run_tick >= 0);
    let mut kept: Vec<i32> = plays.iter().map(|p| p.index).chain(abilities.iter().map(|a| a.index)).collect();
    kept.sort();
    let renumbered = |index: i32| kept.binary_search(&index).expect("a kept command") as i32;
    for p in plays.iter_mut() {
        p.index = renumbered(p.index);
    }
    for a in abilities.iter_mut() {
        a.index = renumbered(a.index);
    }
}
