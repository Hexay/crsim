// Native-derived.
//! A best-of match's replay (BestOfGame rows, `mode_gate::verified_best_of`): one replay holds every round.
//! Each side's deck lists its decks end to end, DECK_SIZE cards each, with one tower selection per deck; a
//! round's deck is picked by a command {didx} (libg FUN_00e55198) or, at its deadline, the first unused one.
//! A play names its card's slot in its deck, and its ticks are replay steps (best_of_run.rs places them).

use crsim_tables::JNode;

use super::draft::DECK_SIZE;
use super::plays::{given_tick, side};
use super::{ReplayScenario, required};
use crate::battle::replay::scenario_plan::{BestOfPlan, DeckPick};
use crate::battle::replay::scenario_error::Scenario;
use crate::battle::unit::standard1v1_battle::Towers;

/// 16.635's deck pick command {didx}.
pub(super) const DECK_PICK: i32 = 15;
/// The decks a best-of side brings (libg's chooser takes didx 0 to 3).
pub const BEST_OF_DECKS: usize = 4;
/// A player data's decks the side may pick (CW_Duel: those not yet used today).
pub(super) const DECKS_FIELD: &str = "di";

impl ReplayScenario {
    pub(super) fn read_best_of_mode(&mut self) -> Scenario<()> {
        self.best_of = self.records.game_mode_best_of(&self.played_mode)?;
        Ok(())
    }

    /// The deck slot a deck index plays from: a best-of side's index within its deck.
    pub(super) fn deck_slot(&self, deck_index: usize) -> usize {
        if self.best_of { deck_index % DECK_SIZE } else { deck_index }
    }

    pub(super) fn is_deck_pick(&self, kind: i32) -> bool {
        self.best_of && kind == DECK_PICK
    }

    /// The side's towers for its battle; a best-of side's per deck go to `per_deck`, its first deck's returned.
    pub(super) fn side_towers(&mut self, deck: JNode<'_>, side: i32, per_deck: &mut Vec<Vec<Towers>>) -> Scenario<Towers> {
        if !self.best_of {
            return if Self::holds_no_tower_selection(deck) { self.default_towers(side) } else { self.towers(deck, side) };
        }
        let towers = self.tower_selections(deck, side, BEST_OF_DECKS)?;
        per_deck.push(towers.clone());
        Ok(towers[0].clone())
    }

    /// The match's decks and deck picks; None for a one-battle mode.
    pub(super) fn best_of_plan(
        &mut self,
        scenario: JNode<'_>,
        accounts: &[[i32; 2]],
        decks: &[Vec<String>],
        towers: Vec<Vec<Towers>>,
    ) -> Scenario<Option<BestOfPlan>> {
        if !self.best_of {
            return Ok(None);
        }
        for (side, deck) in decks.iter().enumerate() {
            if deck.len() != BEST_OF_DECKS * DECK_SIZE {
                self.refuse(
                    format!("a best-of side with {} deck cards, not {} decks of {DECK_SIZE}", deck.len(), BEST_OF_DECKS),
                    format!("battle.deck{side}.sp"),
                )?;
            }
        }
        if accounts.len() != 2 {
            self.refuse(format!("a best-of match of {} players", accounts.len()), "battle")?;
        }
        let mut picks = Vec::new();
        for (index, command) in required(scenario, "cmd")?.elements().enumerate() {
            if required(command, "ct")?.as_int() != DECK_PICK {
                continue;
            }
            let field = format!("cmd[{index}]");
            let body = required(command, "c")?;
            self.only_fields(command, &field, &["ct", "c"])?;
            self.only_fields(body, &format!("{field}.c"), &["t", "t2", "idHi", "idLo", "didx"])?;
            given_tick(body, index as i32)?;
            let deck = required(body, "didx")?.as_int();
            if !(0..BEST_OF_DECKS as i32).contains(&deck) {
                self.refuse(format!("a deck pick of deck {deck}"), format!("{field}.c.didx={deck}"))?;
                continue;
            }
            let side = side(body, &field, accounts)?;
            picks.push(DeckPick { step: required(body, "t2")?.as_int(), side, deck: deck as usize });
        }
        picks.sort_by_key(|p| p.step);
        self.put(
            format!("cmd[].ct={DECK_PICK}"),
            "consumed: a round's deck pick {didx}; a side with none by the deadline takes its first unused deck",
        );
        let available = self.available_decks(required(scenario, "battle")?, decks)?;
        Ok(Some(BestOfPlan { towers, available, picks }))
    }

    /// Each side's decks it may pick: its player data's DECKS_FIELD (a clan war's decks left today), else all;
    /// either way only a full deck (libg FUN_012efea0: every slot holds a card). Round one deals the first deck
    /// even with empty slots.
    fn available_decks(&mut self, battle: JNode<'_>, decks: &[Vec<String>]) -> Scenario<Vec<Vec<usize>>> {
        self.put(
            format!("battle.hbd[i].{DECKS_FIELD}"),
            "consumed: the decks the side may pick (the others count as used), all four when absent",
        );
        let mut available = Vec::new();
        for (side, cards) in decks.iter().enumerate() {
            let full = |d: &usize| cards[d * DECK_SIZE..(d + 1) * DECK_SIZE].iter().all(|c| !c.is_empty());
            let entry = required(battle, "hbd")?.get_index(side);
            let Some(listed) = entry.and_then(|e| e.get(DECKS_FIELD)) else {
                available.push((0..BEST_OF_DECKS).filter(full).collect());
                continue;
            };
            let listed: Vec<i32> = listed.elements().map(|d| d.as_int()).collect();
            if listed.is_empty() || listed.iter().any(|d| !(0..BEST_OF_DECKS as i32).contains(d)) {
                self.refuse(format!("a side's available decks {listed:?}"), format!("battle.hbd[{side}].{DECKS_FIELD}"))?;
            }
            available.push(listed.into_iter().filter(|&d| d >= 0).map(|d| d as usize).filter(full).collect());
        }
        Ok(available)
    }
}
