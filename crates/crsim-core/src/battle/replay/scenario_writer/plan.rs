//! ScenarioWriter.plan: a battle played as a Ladder match as a translated scenario, each play with
//! the packed item its player's client built.

use super::ScenarioWriter;
use crate::battle::data::failure::{Built, Failure, check_argument};
use crate::battle::r#match::evolution_item::EvolutionItem;
use crate::battle::r#match::ladder_match::LadderMatch;
use crate::battle::r#match::match_side::MatchSide;
use crate::battle::r#match::mirror_item::MirrorItem;
use crate::battle::replay::replay_scenario::{
    ITEM_COST_SHIFT, ITEM_COUNT_SHIFT, ITEM_FLAGS_SHIFT, ITEM_INDEX_SHIFT, ITEM_LEVEL_SHIFT, ITEM_OPTION_SHIFT,
};
use crate::battle::replay::scenario_plan::{Ability, Play, Repeated, ScenarioPlan, ScenarioPlanOption};
use crate::battle::unit::standard1v1_battle::{self, Command, CommandKind, Standard1v1Battle};

impl ScenarioWriter {
    /// `plan(battle, level, arenas)`: every deck card no command plays at `level`.
    pub fn plan(&self, battle: &Standard1v1Battle, level: i32, arenas: &[Option<String>]) -> Built<ScenarioPlan> {
        let mut levels = Vec::new();
        for side in 0..sides(battle) {
            let count = battle.ladder().map_or(0, |m| m.side(side as i32).deck().len());
            levels.push(vec![level; count]);
        }
        self.plan_with_levels(battle, &levels, arenas)
    }

    /// `plan(battle, unplayedLevels, arenas)`: each deck card no command plays at its own level.
    pub fn plan_with_levels(
        &self,
        battle: &Standard1v1Battle,
        unplayed_levels: &[Vec<i32>],
        arenas: &[Option<String>],
    ) -> Built<ScenarioPlan> {
        let named = self.arenas(arenas, sides(battle))?;
        let Some(ladder) = battle.ladder() else {
            return Err(Failure::unsupported(
                "a battle outside a match, which no replay holds: a replay plays a Ladder match",
            ));
        };
        let mut decks = Vec::new();
        let mut deck_levels: Vec<Vec<i32>> = Vec::new();
        let mut slot_flags: Vec<Vec<i32>> = Vec::new();
        let mut accounts = Vec::new();
        let words = battle.book.player_words.as_deref().expect("a started match has its players' words");
        for (side, &word) in words.iter().enumerate().take(sides(battle)) {
            let own = ladder.side(side as i32);
            let names: Vec<String> = own.deck().iter().map(|card| card.name.clone()).collect();
            let mut flags = vec![0; names.len()];
            for (index, flag) in flags.iter_mut().enumerate() {
                *flag = own.slot_flags(index as i32);
            }
            deck_levels.push(vec![0; names.len()]);
            decks.push(names);
            slot_flags.push(flags);
            accounts.push([side as i32, word]);
        }
        for command in &battle.book.commands {
            if command.kind == CommandKind::Ability {
                continue;
            }
            let card = played_card(command);
            let index = ladder.deck_index(command.side, card) as usize;
            let levels = &mut deck_levels[command.side as usize];
            if levels[index] != 0 && levels[index] != command.level {
                return Err(Failure::unsupported(format!(
                    "side {} plays {card} at levels {} and {}, where a replay gives each deck card one level",
                    command.side, levels[index], command.level
                )));
            }
            levels[index] = command.level;
        }
        let given = unplayed_levels.len();
        check_argument(given == sides(battle), || format!("two sides' levels, got {given}"))?;
        for side in 0..sides(battle) {
            let played = &mut deck_levels[side];
            let unplayed = &unplayed_levels[side];
            let count = played.len();
            check_argument(unplayed.len() == count, || {
                format!("a side's levels are one per deck card, {count}, got {}", unplayed.len())
            })?;
            for index in 0..count {
                played[index] = if played[index] == 0 { unplayed[index] } else { played[index] };
            }
        }
        let mut plays = Vec::new();
        let mut abilities = Vec::new();
        for (index, command) in battle.book.commands.iter().enumerate() {
            let index = index as i32;
            if command.kind == CommandKind::Ability {
                abilities.push(Ability {
                    index,
                    given_tick: command.given,
                    run_tick: command.tick,
                    side: command.side,
                    object_id: object_id(battle, command)?,
                });
            } else {
                plays.push(self.play(battle, command, index, &slot_flags[command.side as usize])?);
            }
        }
        let excluded = (0..sides(battle)).map(|side| ladder.excluded_evolutions(side as i32).to_vec()).collect();
        ScenarioPlan::new(
            battle.world.seed,
            battle.towers.clone(),
            decks,
            deck_levels,
            slot_flags,
            accounts,
            named,
            battle.book.player_data_choices.clone(),
            plays,
            abilities,
            0,
            excluded,
            ScenarioPlan::NONE_HIDDEN,
            ladder.game_mode.clone(),
        )
    }

    /// A play's command with the packed item its client built.
    fn play(&self, battle: &Standard1v1Battle, command: &Command, index: i32, slot_flags: &[i32]) -> Built<Play> {
        let ladder = battle.ladder().expect("plan checks the match");
        let side = command.side;
        let card = played_card(command);
        let deck_index = ladder.deck_index(side, card);
        let ran = ran(battle, &command.name);
        let from_deck = (command.level - 1).wrapping_shl(ITEM_LEVEL_SHIFT) | (deck_index + 1).wrapping_shl(ITEM_INDEX_SHIFT);
        let mut repeats = None;
        let mut option = None;
        let item;
        match command.kind {
            CommandKind::Mirror => {
                let built: MirrorItem = match ran.and_then(|r| r.mirror.clone()) {
                    Some(mirror) => mirror,
                    None => LadderMatch::mirror_item(&battle.world, side, deck_index, command.level),
                };
                let Some(repeated) = &built.repeats else {
                    return Err(Failure::unsupported(format!(
                        "{}: a Mirror whose item repeats nothing, which a replay's Mirror item cannot carry",
                        command.name
                    )));
                };
                let flags = slot_flags[deck_index as usize];
                // A Mirror in the evolution slot carries its evolution field and count plus 1, as any slot card does.
                let count = if flags & MatchSide::EVOLUTION_SLOT != 0 { built.count + 1 } else { 0 };
                item = built.level_field.wrapping_shl(ITEM_LEVEL_SHIFT)
                    | (built.index + 1).wrapping_shl(ITEM_INDEX_SHIFT)
                    | flags.wrapping_shl(ITEM_FLAGS_SHIFT)
                    | built.field
                    | count.wrapping_shl(ITEM_COUNT_SHIFT)
                    | built.cost.wrapping_shl(ITEM_COST_SHIFT);
                let name = repeated.name.clone();
                repeats = Some(Repeated { id: self.repeated_id(&name)?, name });
            }
            CommandKind::Variant => {
                let built = ran.and_then(|r| r.variant.clone());
                let mut picked = command.option;
                if picked < 0
                    && let Some(b) = &built
                {
                    picked = b.option;
                }
                if picked < 0 {
                    return Err(Failure::unsupported(format!(
                        "{}: a variant play whose option the battle has not picked yet, which its item carries",
                        command.name
                    )));
                }
                let built = match built {
                    Some(variant) => variant,
                    None => ladder.variant_item(side, deck_index, picked),
                };
                item = from_deck | (picked + 1).wrapping_shl(ITEM_OPTION_SHIFT) | built.cost.wrapping_shl(ITEM_COST_SHIFT);
                option = Some(ScenarioPlanOption { index: picked, spell: built.spell.clone(), cost: built.cost });
            }
            _ => {
                let built: EvolutionItem = match ran.and_then(|r| r.evolution.clone()) {
                    Some(evolution) => evolution,
                    None => ladder.item(side, deck_index),
                };
                let flags = slot_flags[deck_index as usize];
                // The count field holds an evolution slot's count plus 1, and nothing for any other card.
                let count = if flags & MatchSide::EVOLUTION_SLOT != 0 { built.count + 1 } else { 0 };
                item = from_deck
                    | flags.wrapping_shl(ITEM_FLAGS_SHIFT)
                    | built.field
                    | count.wrapping_shl(ITEM_COUNT_SHIFT)
                    | built.cost.wrapping_shl(ITEM_COST_SHIFT);
            }
        }
        Ok(Play {
            index,
            given_tick: command.given,
            run_tick: command.tick,
            side,
            card: card.to_owned(),
            level: command.level,
            x: command.x,
            y: command.y,
            item,
            repeats,
            option,
            augmented: None,
        })
    }
}

/// The battle's side count, one tower selection each.
fn sides(battle: &Standard1v1Battle) -> usize {
    battle.towers.len()
}

fn played_card(command: &Command) -> &str {
    command.card.as_deref().expect("a play command names its card")
}

/// The play run under a name, or None while it has not run.
fn ran<'a>(battle: &'a Standard1v1Battle, name: &str) -> Option<&'a standard1v1_battle::Play> {
    battle.book.plays.iter().map(|play| &**play).find(|play| play.name == name)
}

/// The game object id of the unit an ability command names: its own, or that of the unit a play
/// made under the name it gives.
fn object_id(battle: &Standard1v1Battle, command: &Command) -> Built<i32> {
    if command.object_id >= 0 {
        return Ok(command.object_id);
    }
    let unit = command.unit.as_deref().unwrap_or("null");
    for play in &battle.book.plays {
        for &made in &play.units {
            let entity = battle.world.we(made);
            if entity.name() == unit && entity.side() == command.side {
                return Ok(battle.world.slot(made).base().id());
            }
        }
    }
    Err(Failure::unsupported(format!(
        "{} names {unit}, which no play of side {} made: a replay's ability command names its unit by \
         game object id",
        command.name, command.side
    )))
}
