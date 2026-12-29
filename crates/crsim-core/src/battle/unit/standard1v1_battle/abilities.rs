//! Ability commands, the played unit by name, submit and
//! the tick-only play overload. `use_ability(tick, name)` stays the refusing seam.

use crsim_tables::Refusal;

use crate::battle::battle::Battle;
use crate::battle::unit::ability_command;
use crate::pathfinding::grid_entities::EntityRef;

use super::super::battle_world::BattleWorld;
use super::Standard1v1Battle;
use super::commands::{
    AbilityUse, Command, CommandKind, PLAY_DELAY_TICKS, PlayBook, QueuedAbility, StandardCommand,
};
use super::plays::check_delay;

fn refuse_outside_match(name: &str) -> ! {
    std::panic::panic_any(Refusal::new(format!(
        "{name}: an ability command outside a match, which has no champion slots"
    )))
}

impl Standard1v1Battle {
    pub fn use_ability_by_unit(&mut self, tick: i32, side: i32, unit: &str, name: &str) {
        if self.world.ladder.is_none() {
            refuse_outside_match(name);
        }
        self.book.queued_abilities.push(QueuedAbility {
            given: tick - PLAY_DELAY_TICKS,
            tick,
            side,
            unit: Some(unit.to_owned()),
            object_id: -1,
            name: name.to_owned(),
        });
        self.book.commands.push(std::sync::Arc::new(Command {
            name: name.to_owned(),
            kind: CommandKind::Ability,
            given: tick - PLAY_DELAY_TICKS,
            tick,
            side,
            card: None,
            level: 0,
            x: 0,
            y: 0,
            option: -1,
            unit: Some(unit.to_owned()),
            object_id: -1,
        }));
        let command = StandardCommand::AbilityByUnit { side, unit: unit.to_owned(), name: name.to_owned() };
        self.queue(name, tick, command);
    }

    pub fn use_ability_by_id(&mut self, tick: i32, side: i32, object_id: i32, name: &str) {
        self.use_ability_given(tick - PLAY_DELAY_TICKS, tick, side, object_id, name);
    }

    pub fn use_ability_given(&mut self, given: i32, tick: i32, side: i32, object_id: i32, name: &str) {
        check_delay(given, tick, name);
        if self.world.ladder.is_none() {
            refuse_outside_match(name);
        }
        self.book.queued_abilities.push(QueuedAbility {
            given,
            tick,
            side,
            unit: None,
            object_id,
            name: name.to_owned(),
        });
        self.book.commands.push(std::sync::Arc::new(Command {
            name: name.to_owned(),
            kind: CommandKind::Ability,
            given,
            tick,
            side,
            card: None,
            level: 0,
            x: 0,
            y: 0,
            option: -1,
            unit: None,
            object_id,
        }));
        self.queue(name, tick, StandardCommand::AbilityById { side, object_id, name: name.to_owned() });
    }

    /// The card by name, as `play` takes it.
    #[allow(clippy::too_many_arguments)]
    pub fn submit(&mut self, card: &str, level: i32, side: i32, x: i32, y: i32, name: &str) {
        let given = self.battle.tick().max(1);
        self.play_at(given + PLAY_DELAY_TICKS, card, level, side, x, y, name);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn play_at(&mut self, tick: i32, card: &str, level: i32, side: i32, x: i32, y: i32, name: &str) {
        self.play(tick - PLAY_DELAY_TICKS, tick, card, level, side, x, y, name);
    }
}

impl PlayBook {
    pub(super) fn run_ability_by_unit<C>(
        &mut self,
        world: &mut BattleWorld,
        target: &Battle<C>,
        side: i32,
        unit: &str,
        name: &str,
    ) {
        let named = self.played_unit(world, unit);
        let Some(named) = named.filter(|&n| world.we(n).side() == side) else {
            panic!("{name} names {unit}, which no play of side {side} made");
        };
        let outcome = ability_command::run(world, side, named);
        self.ability_uses.push(AbilityUse {
            name: name.to_owned(),
            side,
            unit: unit.to_owned(),
            tick: target.tick(),
            outcome,
        });
    }

    pub(super) fn run_ability_by_id<C>(
        &mut self,
        world: &mut BattleWorld,
        target: &Battle<C>,
        side: i32,
        object_id: i32,
        name: &str,
    ) {
        let mut unit = format!("#{object_id}");
        for play in &self.plays {
            for &made in &play.units {
                if world.slot(made).base().id() == object_id {
                    unit = world.we(made).name().to_owned();
                }
            }
        }
        let outcome = ability_command::run_by_id(world, side, object_id);
        self.ability_uses.push(AbilityUse { name: name.to_owned(), side, unit, tick: target.tick(), outcome });
    }

    pub(super) fn played_unit(&self, world: &BattleWorld, name: &str) -> Option<EntityRef> {
        for play in &self.plays {
            for &unit in &play.units {
                if world.we(unit).name() == name {
                    return Some(unit);
                }
            }
        }
        None
    }
}
