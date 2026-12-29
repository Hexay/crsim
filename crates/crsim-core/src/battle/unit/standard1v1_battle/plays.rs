//! The battle's commands: what each play was given as, the queue by name, withdrawal, and a deck
//! card's play as it runs (gate, pay, then placement.rs's `place`).

use std::sync::Arc;

use crsim_tables::Refusal;

use crate::battle::battle::Battle;
use crate::battle::data::client_17_456;
use crate::pathfinding::grid::tile_map::TileMap;
use crate::battle::deploy::deploy_card::DeployCard;
use crate::battle::r#match::ladder_match::LadderMatch;
use crate::battle::r#match::match_side::MatchSide;
use crate::battle::unit::world_entity::thrown;

use super::super::battle_world::BattleWorld;
use super::Standard1v1Battle;
use super::commands::{
    CommandKind, GivenItem, PLAY_DELAY_TICKS, Pay, Play, PlayBook, PlayKind, QueuedPlay, StandardCommand,
};

impl Standard1v1Battle {
    /// `play(given, tick, card, level, side, x, y, name)` with the card named, as ReplayBattle's
    /// caller looks it up (`records.card`).
    #[allow(clippy::too_many_arguments)]
    pub fn play(&mut self, given: i32, tick: i32, card: &str, level: i32, side: i32, x: i32, y: i32, name: &str) {
        let card = thrown(self.world.records().card(card));
        self.play_card(given, tick, card, level, side, x, y, name);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn play_card(
        &mut self,
        given: i32,
        tick: i32,
        card: Arc<DeployCard>,
        level: i32,
        side: i32,
        x: i32,
        y: i32,
        name: &str,
    ) {
        check_delay(given, tick, name);
        let map = self.world.tile_map;
        let on_1v1 = std::ptr::eq(map, TileMap::standard_1v1());
        if let Some(refusal) = client_17_456::map_refusal(&card.name, on_1v1, std::ptr::eq(map, TileMap::team_2v2())) {
            std::panic::panic_any(Refusal::new(refusal));
        }
        self.book.queued_plays.push(Arc::new(QueuedPlay {
            given,
            tick,
            side,
            card: card.name.clone(),
            kind: PlayKind::Card,
            name: name.to_owned(),
        }));
        self.book.given(name, CommandKind::Card, given, tick, side, &card.name, level, x, y, -1);
        let action = StandardCommand::Play { given, card, level, side, x, y, name: name.to_owned() };
        self.queue(name, tick, action);
    }

    /// Fixes what the command named `name` gives its play's item (`GivenItem`).
    pub fn give_item(&mut self, name: &str, item: GivenItem) {
        self.book.given_items.insert(name.to_owned(), item);
    }

    /// The card a replayed Mirror's command names (fs), if `give_item` fixed one.
    pub fn given_repeats(&self, name: &str) -> Option<String> {
        self.book.given_items.get(name).and_then(|g| g.repeats.clone())
    }

    pub fn withdraw(&mut self, name: &str) {
        let mut waiting = false;
        if let Some(queued) = self.book.queued_by_name.get(name) {
            for &id in queued {
                waiting |= self.battle.unqueue(id);
            }
        }
        if !waiting {
            panic!("{name} is not a command waiting to run");
        }
        self.book.queued_by_name.remove(name);
        self.book.commands.retain(|c| c.name != name);
        self.book.queued_plays.retain(|p| p.name != name);
        self.book.queued_abilities.retain(|a| a.name != name);
        self.book.given_items.remove(name);
    }
}

pub(super) fn check_delay(given: i32, tick: i32, name: &str) {
    if tick - given != PLAY_DELAY_TICKS {
        std::panic::panic_any(Refusal::new(format!(
            "{name}: a command given on tick {given} to run on tick {tick}, not {PLAY_DELAY_TICKS} \
             ticks later as the game runs every command, is not modelled"
        )));
    }
}

impl PlayBook {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn run_play<C>(
        &mut self,
        world: &mut BattleWorld,
        target: &Battle<C>,
        given: i32,
        card: &Arc<DeployCard>,
        level: i32,
        side: i32,
        x: i32,
        y: i32,
        name: &str,
    ) {
        let mut pay = None;
        let mut item = None;
        let mut cast = card.clone();
        if world.ladder.is_some() {
            let deck_index = super::augment::slot_of(world, side, &card.name);
            let ladder = world.ladder.as_ref().expect("a match");
            let given_field = self.given_items.get(name).map(|g| g.field);
            // A given field needs no count, so neither count refusal applies to it.
            if given_field.is_none() && (ladder.side(side).slot_flags(deck_index) & MatchSide::EVOLUTION_SLOT) != 0 {
                self.check_none_due(given, target.tick(), side, &card.name, name);
                check_count_known(world, side, deck_index, &card.name, name);
            }
            let evolution = match given_field {
                Some(field) => ladder.item_as(side, deck_index, field),
                None => ladder.item(side, deck_index),
            };
            let code = LadderMatch::gate(world, side, deck_index, evolution.cost, target.tick());
            if code != 0 {
                world.ladder.as_mut().expect("a match").refused(side, &evolution);
                self.plays.push(Arc::new(Play {
                    name: name.to_owned(),
                    side,
                    x,
                    y,
                    tick: target.tick(),
                    result: None,
                    units: Vec::new(),
                    match_code: code,
                    mirror: None,
                    variant: None,
                    evolution: Some(evolution),
                }));
                return;
            }
            pay = Some(Pay::Item(evolution.clone()));
            if evolution.field != 0 {
                let spell = thrown(world.records().card(&evolution.spell.name));
                cast = Arc::new(spell.with_stagger_of(card));
            }
            item = Some(evolution);
        }
        self.place(world, target, &cast, level, side, x, y, name, pay, None, None, item);
    }

    pub(super) fn check_none_due(&self, given: i32, tick: i32, side: i32, card: &str, name: &str) {
        for other in &self.queued_plays {
            if other.side == side && other.card == card && other.tick >= given && other.tick < tick {
                std::panic::panic_any(Refusal::new(format!(
                    "{name}: a play of {card}, an evolution slot's card, given while another play \
                     of it is due, which the client builds from the count before that play, is \
                     not modelled"
                )));
            }
        }
    }
}

pub(super) fn check_count_known(world: &BattleWorld, side: i32, deck_index: i32, card: &str, name: &str) {
    let ladder = world.ladder.as_ref().expect("a match");
    if ladder.side(side).evolution_count_unknown(deck_index) {
        std::panic::panic_any(Refusal::new(format!(
            "{name}: a play of {card}, an evolution slot's card, after a play of it refused at its \
             placement, whose count the client may or may not have moved, is not modelled"
        )));
    }
}
