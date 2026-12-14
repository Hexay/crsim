//! The elixir a side has paid or promised when a variant
//! play picks its option, and the promises the pick cannot know.

use crate::pathfinding::grid_entities::EntityRef;

use super::super::super::battle_world::{BattleWorld, Slot};
use super::super::commands::{PROMISE_TICKS, PlayBook, PlayKind, QueuedAbility, QueuedPlay};
use super::super::mirror::refused_play;
use super::{pick_tick, refuse};

impl PlayBook {
    pub(super) fn paid(&self, _world: &BattleWorld, queued: &QueuedPlay) -> bool {
        for play in &self.plays {
            if play.name == queued.name {
                return play.match_code == 0 && play.result.as_ref().is_some_and(|r| r.placed());
            }
        }
        false
    }

    pub(super) fn promised(&self, world: &BattleWorld, queued: &QueuedPlay, name: &str) -> i32 {
        let side = queued.side;
        let pick = pick_tick(queued);
        let ladder = world.ladder.as_ref().expect("a match");
        let mut total = 0;
        for other in &self.queued_plays {
            let other_given = other.given;
            if other.name == queued.name
                || other.side != side
                || other_given > pick - 2
                || other.tick < pick
                || (other.tick == pick && self.paid(world, other))
            {
                continue;
            }
            if other.kind != PlayKind::Card {
                refuse(format!(
                    "{name}: a variant play given while a Mirror's play of its side is pending, whose \
                     item's cost the pick would set aside, is not modelled"
                ));
            }
            total += ladder.item(side, ladder.deck_index(side, &other.card)).cost;
        }
        total
    }

    pub(super) fn abilities_promised(&self, world: &BattleWorld, queued: &QueuedPlay, name: &str) -> i32 {
        let side = queued.side;
        let pick = pick_tick(queued);
        let mut total = 0;
        for ability in &self.queued_abilities {
            if ability.side == side && ability.given <= pick - 2 && ability.tick > pick {
                total += self.ability_cost(world, ability, name);
            }
        }
        total
    }

    pub(super) fn ability_cost(&self, world: &BattleWorld, ability: &QueuedAbility, name: &str) -> i32 {
        let mut unit: Option<EntityRef> = None;
        if let Some(named) = &ability.unit {
            unit = self.played_unit(world, named);
        } else {
            for play in &self.plays {
                for &made in &play.units {
                    if world.slot(made).base().id() == ability.object_id {
                        unit = Some(made);
                    }
                }
            }
            for &entity in world.holder.entities() {
                if unit.is_none()
                    && world.slot(entity).base().id() == ability.object_id
                    && matches!(world.slot(entity), Slot::Character(_))
                {
                    unit = Some(entity);
                }
            }
        }
        match unit.and_then(|u| world.we(u).data.ability.as_ref()) {
            Some(data) => data.mana_cost,
            None => refuse(format!(
                "{name}: a variant play given while an ability command of its side is pending that \
                 names no unit with an ability, whose cost is not known, is not modelled"
            )),
        }
    }

    pub(super) fn check_promises_known(&self, _world: &BattleWorld, queued: &QueuedPlay, name: &str) {
        let side = queued.side;
        let given = queued.given;
        let pick = pick_tick(queued);
        for other in &self.queued_plays {
            if other.name != queued.name && other.side == side && other.given >= pick - 1 && other.tick <= queued.tick {
                refuse(format!(
                    "{name}: a variant play given within two ticks after another play of its side, \
                     whose cost the player's client may not yet set aside, is not modelled"
                ));
            }
        }
        for other in &self.queued_plays {
            let Some(play) = self.ran_play(&other.name).map(|i| &self.plays[i]) else {
                continue;
            };
            if play.side == side && refused_play(play) && other.given + PROMISE_TICKS >= pick - 2 && play.tick <= pick {
                refuse(format!(
                    "{name}: a variant play given while a play of its side refused at its run may \
                     still hold back its cost, is not modelled"
                ));
            }
        }
        for ability in &self.queued_abilities {
            let ability_given = ability.given;
            if ability.side == side && ability_given >= pick - 1 && ability_given <= given {
                refuse(format!(
                    "{name}: a variant play given within two ticks after an ability command of its \
                     side, whose cost the player's client may not yet set aside, is not modelled"
                ));
            }
            if ability.side == side && ability.tick == pick {
                refuse(format!(
                    "{name}: a variant play given in the tick after an ability command of its side \
                     runs, which runs before the pick reads the elixir, is not modelled"
                ));
            }
        }
    }
}
