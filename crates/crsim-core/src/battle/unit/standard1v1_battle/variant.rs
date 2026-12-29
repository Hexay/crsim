//! Variant plays (picked or given an option), their run, and
//! the elixir a side has paid or promised. `play_variant(tick, name)` stays the refusing seam.
//! Split: variant/promises.rs holds the elixir (paid, the promises and their checks).

mod promises;

use std::sync::Arc;

use crsim_tables::Refusal;

use crate::battle::battle::Battle;
use crate::battle::r#match::ladder_match::LadderMatch;
use crate::battle::unit::world_entity::thrown;

use super::super::battle_world::BattleWorld;
use super::Standard1v1Battle;
use super::commands::{
    CommandKind, PLAY_DELAY_TICKS, Pay, Play, PlayBook, PlayKind, QueuedPlay, StandardCommand, VARIANT_PICK_TICKS,
};
use super::plays::check_delay;

pub(super) fn refuse(message: String) -> ! {
    std::panic::panic_any(Refusal::new(message))
}

impl Standard1v1Battle {
    /// The option is picked from the king's elixir 22 ticks before (two commands).
    #[allow(clippy::too_many_arguments)]
    pub fn play_variant_picked(&mut self, tick: i32, card: &str, level: i32, side: i32, x: i32, y: i32, name: &str) {
        if self.world.ladder.is_none() {
            refuse(format!("{card} outside a match, which picks its option from a king's elixir"));
        }
        if tick < VARIANT_PICK_TICKS {
            panic!(
                "{name}: a variant play runs on tick 22 or later, its option picked after the step 22 \
                 ticks before"
            );
        }
        let queued = QueuedPlay {
            given: tick - PLAY_DELAY_TICKS,
            tick,
            side,
            card: card.to_owned(),
            kind: PlayKind::Variant,
            name: name.to_owned(),
        };
        let pick = pick_tick(&queued);
        self.book.queued_plays.push(Arc::new(queued));
        self.book.given(name, CommandKind::Variant, tick - PLAY_DELAY_TICKS, tick, side, card, level, x, y, -1);
        self.book.variant_options.insert(name.to_owned(), -1);
        let pick_command = StandardCommand::VariantPick { card: card.to_owned(), side, name: name.to_owned() };
        self.queue(name, pick, pick_command);
        let play_command =
            StandardCommand::VariantPicked { card: card.to_owned(), level, x, y, name: name.to_owned() };
        self.queue(name, tick, play_command);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn play_variant_option(
        &mut self,
        tick: i32,
        card: &str,
        option: i32,
        level: i32,
        side: i32,
        x: i32,
        y: i32,
        name: &str,
    ) {
        self.play_variant_given(tick - PLAY_DELAY_TICKS, tick, card, option, level, side, x, y, name);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn play_variant_given(
        &mut self,
        given: i32,
        tick: i32,
        card: &str,
        option: i32,
        level: i32,
        side: i32,
        x: i32,
        y: i32,
        name: &str,
    ) {
        check_delay(given, tick, name);
        let Some(ladder) = self.world.ladder.as_ref() else {
            refuse(format!("{card} outside a match, which has no hand to play it from"));
        };
        let Some(variant) = &ladder.side(side).deck()[ladder.deck_index(side, card) as usize].variant else {
            panic!("{card} is not a variant card");
        };
        if !(option >= 0 && (option as usize) < variant.options.len()) {
            panic!("{name}: {card} has no option {option}");
        }
        let queued =
            QueuedPlay { given, tick, side, card: card.to_owned(), kind: PlayKind::Variant, name: name.to_owned() };
        self.book.queued_plays.push(Arc::new(queued));
        self.book.given(name, CommandKind::Variant, given, tick, side, card, level, x, y, option);
        let command = StandardCommand::Variant { card: card.to_owned(), option, level, x, y, name: name.to_owned() };
        self.queue(name, tick, command);
    }
}

impl PlayBook {
    /// stores the option in `variant_options[name]`.
    pub(super) fn run_variant_pick<C>(
        &mut self,
        world: &mut BattleWorld,
        _target: &Battle<C>,
        card: &str,
        side: i32,
        name: &str,
    ) {
        let queued = self.queued_named(name);
        let promised = self.promised(world, &queued, name);
        let ladder = world.ladder.as_ref().expect("a match");
        let option = ladder.pick_option(side, card, promised);
        self.variant_options.insert(name.to_owned(), option);
        let abilities = self.abilities_promised(world, &queued, name);
        let ladder = world.ladder.as_ref().expect("a match");
        if abilities > 0 && ladder.pick_option(side, card, promised + abilities) != option {
            refuse(format!(
                "{name}: a variant play given while an ability command of its side is pending, whose \
                 cost set aside would change the option picked, is not modelled"
            ));
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn run_variant_picked<C>(
        &mut self,
        world: &mut BattleWorld,
        target: &Battle<C>,
        card: &str,
        level: i32,
        x: i32,
        y: i32,
        name: &str,
    ) {
        let queued = self.queued_named(name);
        self.check_promises_known(world, &queued, name);
        let option = self.variant_options.get(name).copied().unwrap_or(-1);
        self.run_variant(world, target, &queued, card, level, x, y, name, option);
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn run_variant_command<C>(
        &mut self,
        world: &mut BattleWorld,
        target: &Battle<C>,
        card: &str,
        option: i32,
        level: i32,
        x: i32,
        y: i32,
        name: &str,
    ) {
        let queued = self.queued_named(name);
        self.run_variant(world, target, &queued, card, level, x, y, name, option);
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn run_variant<C>(
        &mut self,
        world: &mut BattleWorld,
        target: &Battle<C>,
        queued: &QueuedPlay,
        card: &str,
        level: i32,
        x: i32,
        y: i32,
        name: &str,
        option: i32,
    ) {
        let side = queued.side;
        let ladder = world.ladder.as_ref().expect("a match");
        let deck_index = ladder.deck_index(side, card);
        let item = ladder.variant_item(side, deck_index, option);
        let code = LadderMatch::gate(world, side, deck_index, item.cost, target.tick());
        if code != 0 {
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
                variant: Some(item),
                evolution: None,
            }));
            return;
        }
        let spell = thrown(world.records().card(&item.spell));
        let pay = Some(Pay::Variant(item.clone()));
        self.place(world, target, &spell, level, side, x, y, name, pay, None, Some(item), None);
    }
}

pub(super) fn pick_tick(queued: &QueuedPlay) -> i32 {
    queued.tick - VARIANT_PICK_TICKS + 1
}
