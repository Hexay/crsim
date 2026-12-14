//! What a step of the standard battle runs against: the mode (Endless or the world's Ladder
//! match), the world's holder, and the plays' bodies.


use crate::battle::battle::{Battle, BattleHost};
use crate::battle::battle_mode::BattleMode;
use crate::battle::entity_holder;
use crate::battle::r#match::ladder_match::{LadderHost, LadderMatch};

use super::super::battle_world::BattleWorld;
use super::augment;
use super::commands::{PlayBook, StandardCommand};

pub(super) struct StandardHost<'a> {
    pub world: &'a mut BattleWorld,
    pub book: &'a mut PlayBook,
}

pub(super) fn is_over(host: &mut StandardHost<'_>, mode: BattleMode) -> bool {
    match mode {
        BattleMode::Endless => false,
        BattleMode::Ladder => LadderMatch::is_over(host.world),
    }
}

impl BattleHost<StandardCommand> for StandardHost<'_> {
    fn is_over(&mut self, battle: &Battle<StandardCommand>) -> bool {
        is_over(self, battle.mode())
    }

    fn before_commands(&mut self, battle: &mut Battle<StandardCommand>) {
        if battle.mode() == BattleMode::Ladder {
            LadderMatch::before_commands(self.world);
            if battle.tick() == 0 && self.drafts() {
                let words = self.book.player_words.as_deref().expect("the match's player words");
                let ladder = self.world.ladder.as_mut().expect("the match");
                let (order, draws) = (&self.world.draft_deal_order, &self.world.draft_draws);
                ladder.redeal_after_draft(&mut self.world.random, words, order, draws);
            }
        }
    }

    fn replaces_step(&mut self, battle: &mut Battle<StandardCommand>) -> bool {
        if battle.mode() == BattleMode::Ladder && augment::paused(self.world) {
            battle.run_commands(self);
            augment::paused_step(self.world);
            // Native 20261203-071751: a play landing in a pause shows its units at once, unticked (libg om.vt+0x18(om, 0)).
            entity_holder::cleanup(self.world);
            return true;
        }
        battle.mode() == BattleMode::Ladder && LadderMatch::replaces_step(self, battle)
    }

    fn update(&mut self, battle: &mut Battle<StandardCommand>) -> bool {
        match battle.mode() {
            BattleMode::Endless => true,
            BattleMode::Ladder => {
                augment::before_update(self.world, battle.tick());
                LadderMatch::update(self.world, augment::battle_tick(self.world, battle.tick()))
            }
        }
    }

    fn after_tick(&mut self, battle: &mut Battle<StandardCommand>, ticked: bool) {
        if battle.mode() == BattleMode::Ladder {
            LadderMatch::after_tick(self.world, ticked);
        }
    }

    fn execute(&mut self, battle: &mut Battle<StandardCommand>, command: StandardCommand) {
        match command {
            StandardCommand::Play { given, card, level, side, x, y, name } => {
                self.book.run_play(self.world, battle, given, &card, level, side, x, y, &name);
            }
            StandardCommand::AbilityByUnit { side, unit, name } => {
                self.book.run_ability_by_unit(self.world, battle, side, &unit, &name);
            }
            StandardCommand::AbilityById { side, object_id, name } => {
                self.book.run_ability_by_id(self.world, battle, side, object_id, &name);
            }
            StandardCommand::Mirror { card, level, side, x, y, name } => {
                self.book.run_mirror_command(self.world, battle, &card, level, side, x, y, &name);
            }
            StandardCommand::VariantPick { card, side, name } => {
                self.book.run_variant_pick(self.world, battle, &card, side, &name);
            }
            StandardCommand::VariantPicked { card, level, x, y, name } => {
                self.book.run_variant_picked(self.world, battle, &card, level, x, y, &name);
            }
            StandardCommand::Variant { card, option, level, x, y, name } => {
                self.book.run_variant_command(self.world, battle, &card, option, level, x, y, &name);
            }
            StandardCommand::Deploy { character } => {
                self.book.run_deploy(self.world, battle, character);
            }
            StandardCommand::PlaceAreaEffect { row, level, side, x, y, name } => {
                self.book.run_place_area_effect(self.world, battle, &row, level, side, x, y, &name);
            }
            StandardCommand::ScheduleAction { owner, action } => {
                self.book.run_schedule_action(self.world, battle, owner, action);
            }
            StandardCommand::AugmentSelect { side, index } => {
                self.world.augment.as_mut().expect("an augment").select(side as usize, index);
            }
            StandardCommand::AugmentedPlay { given, swap, cost, level, side, x, y, name } => {
                self.book.run_augmented_play(self.world, battle, given, (&swap.0, &swap.1, cost), level, side, x, y, &name);
            }
        }
    }

    fn holder_tick(&mut self, tick: i32) {
        entity_holder::tick(self.world, augment::battle_tick(self.world, tick));
    }

    fn holder_cleanup(&mut self) {
        entity_holder::cleanup(self.world);
    }
}

impl StandardHost<'_> {
    fn drafts(&self) -> bool {
        let (Some(records), Some(ladder)) = (self.world.records.as_ref(), self.world.ladder.as_ref()) else {
            return false;
        };
        records.game_mode_drafts(&ladder.game_mode).expect("the match's game mode row")
    }
}

impl LadderHost<StandardCommand> for StandardHost<'_> {
    type World = BattleWorld;

    fn world(&mut self) -> &mut BattleWorld {
        self.world
    }
}
