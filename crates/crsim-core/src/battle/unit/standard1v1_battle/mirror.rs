//! The Mirror's plays and run, its source play, the giving
//! check PlayerCommands runs, and the plays by name. `play_mirror(tick, name)` stays the
//! refusing seam; the delay check is plays.rs's `check_delay`.

use crsim_tables::Refusal;

use crate::battle::battle::Battle;
use crate::battle::deploy::card_placement::{CardPlacementResult, NO_POSITION};
use crate::battle::r#match::ladder_match::LadderMatch;
use crate::battle::r#match::match_side::MatchSide;
use crate::battle::unit::world_entity::thrown;

use super::super::battle_world::BattleWorld;
use super::Standard1v1Battle;
use super::commands::{
    CommandKind, PLAY_DELAY_TICKS, PROMISE_TICKS, Pay, Play, PlayBook, PlayKind, QueuedPlay,
    StandardCommand,
};
use super::plays::{check_count_known, check_delay};

pub(super) const MIRROR_IN_TICK: &str = ": a Mirror given in the tick of another play of its side, \
     which the player's client does not list until the next step, is not modelled";

fn refuse(message: String) -> ! {
    std::panic::panic_any(Refusal::new(message))
}

impl Standard1v1Battle {
    #[allow(clippy::too_many_arguments)]
    pub fn play_mirror_at(&mut self, tick: i32, card: &str, level: i32, side: i32, x: i32, y: i32, name: &str) {
        self.play_mirror_given(tick - PLAY_DELAY_TICKS, tick, card, level, side, x, y, name);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn play_mirror_given(
        &mut self,
        given: i32,
        tick: i32,
        card: &str,
        level: i32,
        side: i32,
        x: i32,
        y: i32,
        name: &str,
    ) {
        check_delay(given, tick, name);
        if self.world.ladder.is_none() {
            refuse("the Mirror outside a match, which keeps no last card to play again".to_owned());
        }
        let queued =
            QueuedPlay { given, tick, side, card: card.to_owned(), kind: PlayKind::Mirror, name: name.to_owned() };
        self.book.queued_plays.push(std::sync::Arc::new(queued));
        self.book.given(name, CommandKind::Mirror, given, tick, side, card, level, x, y, -1);
        let command = StandardCommand::Mirror { card: card.to_owned(), level, side, x, y, name: name.to_owned() };
        self.queue(name, tick, command);
    }

    pub fn check_giving(&self, given: i32, side: i32, deck_index: i32, name: &str) {
        let Some(ladder) = self.world.ladder.as_ref() else {
            panic!("{name}: a player's play is given in a match");
        };
        let card = &ladder.side(side).deck()[deck_index as usize];
        let kind = if card.mirror {
            PlayKind::Mirror
        } else if card.variant.is_some() {
            PlayKind::Variant
        } else {
            PlayKind::Card
        };
        let tick = given + PLAY_DELAY_TICKS;
        let giving = QueuedPlay { given, tick, side, card: card.name.clone(), kind, name: name.to_owned() };
        // A replayed Mirror names what it repeats (fs), so the client's unlisted same-tick play is moot.
        let names_repeat = self.book.given_items.get(name).is_some_and(|g| g.repeats.is_some());
        for other in &self.book.queued_plays {
            if kind == PlayKind::Mirror && !names_repeat && given_in_mirrors_tick(&giving, other) {
                refuse(format!("{name}{MIRROR_IN_TICK}"));
            }
            if other.kind == PlayKind::Mirror && given_in_mirrors_tick(other, &giving) {
                refuse(format!(
                    "{name}: a play given in the tick of the Mirror's play {} of its side, which that \
                     Mirror's run refuses, is not modelled: the player's client does not list a play \
                     until the next step",
                    other.name
                ));
            }
        }
        let run_index = ladder.deck_index(side, &card.name);
        if kind != PlayKind::Variant && (ladder.side(side).slot_flags(run_index) & MatchSide::EVOLUTION_SLOT) != 0 {
            self.book.check_none_due(given, tick, side, &card.name, name);
            check_count_known(&self.world, side, run_index, &card.name, name);
        }
    }
}

impl PlayBook {
    /// the queued play is the one named `name`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn run_mirror_command<C>(
        &mut self,
        world: &mut BattleWorld,
        target: &Battle<C>,
        card: &str,
        level: i32,
        side: i32,
        x: i32,
        y: i32,
        name: &str,
    ) {
        let queued = self.queued_named(name);
        debug_assert_eq!(queued.side, side);
        self.run_mirror(world, target, &queued, card, level, x, y, name);
    }

    /// The QueuedPlay a command closed over, by its unique name.
    pub(super) fn queued_named(&self, name: &str) -> QueuedPlay {
        self.queued_plays.iter().find(|q| q.name == name).map(|q| (**q).clone()).expect("a queued play runs")
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn run_mirror<C>(
        &mut self,
        world: &mut BattleWorld,
        target: &Battle<C>,
        queued: &QueuedPlay,
        card: &str,
        level: i32,
        x: i32,
        y: i32,
        name: &str,
    ) {
        let side = queued.side;
        let refused_source = self.mirror_source(queued, name);
        let ladder = world.ladder.as_ref().expect("a match");
        let deck_index = ladder.deck_index(side, card);
        if (ladder.side(side).slot_flags(deck_index) & MatchSide::EVOLUTION_SLOT) != 0 {
            self.check_none_due(queued.given, target.tick(), side, card, name);
            check_count_known(world, side, deck_index, card, name);
        }
        let item = match refused_source {
            None => LadderMatch::mirror_item(world, side, deck_index, level),
            Some(source) => {
                let evolution = self.plays[source].evolution.clone().expect("a card play's item");
                LadderMatch::mirror_item_of(world, side, deck_index, level, &evolution)
            }
        };
        let item = match self.given_items.get(name).and_then(|g| g.repeats.as_deref()) {
            Some(fs) => LadderMatch::mirror_item_repeating(world, side, item, fs),
            None => item,
        };
        let code = LadderMatch::gate(world, side, deck_index, item.cost, target.tick());
        let play = |result, code, item| {
            std::sync::Arc::new(Play {
                name: name.to_owned(),
                side,
                x,
                y,
                tick: target.tick(),
                result,
                units: Vec::new(),
                match_code: code,
                mirror: Some(item),
                variant: None,
                evolution: None,
            })
        };
        if code != 0 {
            world.ladder.as_mut().expect("a match").mirror_refused(side, &item);
            self.plays.push(play(None, code, item));
            return;
        }
        let Some(repeats) = item.repeats.clone() else {
            world.ladder.as_mut().expect("a match").mirror_refused(side, &item);
            let refused = CardPlacementResult {
                code: NO_POSITION,
                x: 0,
                y: 0,
                interval: None,
                origin_lane: 0,
                units: Vec::new(),
            };
            self.plays.push(play(Some(refused), 0, item));
            return;
        };
        let records = world.records();
        let base = thrown(records.card(&repeats.name));
        let repeated = thrown(records.with_stagger_of_card(&base, card));
        let item_level = item.level();
        self.place(
            world,
            target,
            &repeated,
            item_level,
            side,
            x,
            y,
            name,
            Some(Pay::Mirror(item.clone())),
            Some(item),
            None,
            None,
        );
    }

    /// An index into `plays`.
    pub(super) fn mirror_source(&self, queued: &QueuedPlay, name: &str) -> Option<usize> {
        let side = queued.side;
        let given = queued.given;
        let mut last: Option<&QueuedPlay> = None;
        let mut last_run = 0;
        let mut last_uncertain = false;
        let mirror_at = self.queued_plays.iter().position(|q| q.name == queued.name);
        for (at, other) in self.queued_plays.iter().enumerate() {
            if other.name == queued.name || other.side != side || other.tick > queued.tick {
                continue;
            }
            let other_given = other.given;
            // Native-derived: a play given in the Mirror's tick that also runs after it in that
            // tick is not yet listed, so not its source.
            let runs_after = other.tick == queued.tick && mirror_at.is_some_and(|m| at > m);
            if given_in_mirrors_tick(queued, other) && runs_after {
                continue;
            }
            if given_in_mirrors_tick(queued, other) {
                if self.given_items.get(name).is_some_and(|g| g.repeats.is_some()) {
                    continue;
                }
                refuse(format!("{name}{MIRROR_IN_TICK}"));
            }
            let run = self.play_named(&other.name);
            let refused = refused_play(&self.plays[run]);
            let due = other_given + PROMISE_TICKS;
            let listed = other.tick >= given || (refused && due >= given + 2);
            let uncertain = !listed && refused && due >= given - 2;
            if (listed || uncertain) && last.is_none_or(|l| other_given >= l.given) {
                last = Some(other);
                last_run = run;
                last_uncertain = uncertain;
            }
        }
        let last = last?;
        if last_uncertain {
            refuse(format!(
                "{name}: a Mirror given about the tick the promise of a play of its side refused at \
                 its run is dropped, which the client may still repeat, is not modelled"
            ));
        }
        if last.kind == PlayKind::Mirror {
            refuse(format!(
                "{name}: a Mirror given while its client lists a Mirror's play of its side as \
                 promised, whose item it would repeat, is not modelled"
            ));
        }
        if !refused_play(&self.plays[last_run]) {
            return None;
        }
        if last.kind != PlayKind::Card {
            refuse(format!(
                "{name}: a Mirror given while its client lists a variant play of its side the match \
                 refused at its run, which it would repeat as the option played, is not modelled"
            ));
        }
        Some(last_run)
    }

    /// An index into `plays`.
    pub(super) fn play_named(&self, name: &str) -> usize {
        self.ran_play(name).unwrap_or_else(|| panic!("{name} has not run"))
    }

    /// An index into `plays`.
    pub(super) fn ran_play(&self, name: &str) -> Option<usize> {
        self.plays.iter().position(|p| p.name == name)
    }
}

/// `play.matchCode() != 0 || play.result() == null || !play.result().placed()`.
pub(super) fn refused_play(play: &Play) -> bool {
    play.match_code != 0 || play.result.as_ref().is_none_or(|r| !r.placed())
}

/// `other != mirror` is identity; a queued play is unique by name.
pub(super) fn given_in_mirrors_tick(mirror: &QueuedPlay, other: &QueuedPlay) -> bool {
    other.name != mirror.name
        && other.side == mirror.side
        && other.tick <= mirror.tick
        && other.given >= mirror.given
}
