//! A scenario plan as a battle: the towers, the seed, the player-data draws and the Ladder match,
//! then each command queued under its index's name (`cmd<i>`).

use std::collections::BTreeMap;
use std::sync::Arc;

use crsim_tables::battle::data::game_tables::GameTables;

use crate::battle::data::client_17_456;
use crate::battle::data::failure::Built;
use crate::battle::unit::standard1v1_battle::{self, GivenItem, Standard1v1Battle};

use super::replay_scenario::ReplayScenario;
use super::scenario_plan::ScenarioPlan;
use super::scenario_error::UnsupportedScenario;

pub fn build(tables: &Arc<GameTables>, plan: &ScenarioPlan) -> Built<Standard1v1Battle> {
    let mut battle = idle(tables, plan)?;
    queue_commands(&mut battle, plan, 0)?;
    Ok(battle)
}

/// The battle with no command queued.
pub fn idle(tables: &Arc<GameTables>, plan: &ScenarioPlan) -> Built<Standard1v1Battle> {
    let mut battle = arena(tables, plan)?;
    start_match(&mut battle, plan)?;
    Ok(battle)
}

/// The plan's arena and towers, before the match: its mode's (Touchdown's own map), else the standard one.
pub fn arena(tables: &Arc<GameTables>, plan: &ScenarioPlan) -> Built<Standard1v1Battle> {
    if standard1v1_battle::is_touchdown(tables, &plan.game_mode)? {
        return Standard1v1Battle::touchdown(tables, &plan.raised_towers());
    }
    Standard1v1Battle::new(tables, &plan.raised_towers(), true)
}

/// `idle` past the towers, which draw nothing: the seed, the player-data draws and the match.
/// A caller keeping the draw log starts it between the two.
pub fn start_match(battle: &mut Standard1v1Battle, plan: &ScenarioPlan) -> Built<()> {
    battle.world.seed(plan.seed);
    battle.world.clan_war = plan.clan_war;
    battle.world.draft_deal_order = plan.draft_deal_order.clone();
    battle.world.draft_draws = plan.draft_draws.clone();
    for &choices in &plan.player_data_choices {
        battle.add_player_data(choices);
    }
    let words: Vec<i32> = plan.accounts.iter().take(plan.decks.len()).map(|account| account[1]).collect();
    battle.start_ladder_match_in_mode(
        &plan.decks,
        &words,
        &plan.slot_flags,
        &plan.excluded_evolutions,
        &plan.game_mode,
    )?;
    if !plan.own_decks.is_empty() {
        let records = Arc::clone(battle.world.records.as_ref().expect("the world is loaded"));
        let ladder = battle.world.ladder.as_mut().expect("the match started");
        ladder.deal_before_draft(&records, &plan.own_decks, &words)?;
    }
    if plan.hidden_side != ScenarioPlan::NONE_HIDDEN {
        let ladder = battle.world.ladder.as_mut().expect("the match started");
        // A 2v2 observer is a team (reference.py observer_side): every player of the other team is hidden.
        let hidden = if ladder.is_team_vs_team() { ladder.players_of(plan.hidden_side) } else { vec![plan.hidden_side] };
        for side in hidden {
            ladder.hide_deck(side);
        }
    }
    Ok(())
}

/// Queues every command the plan runs from `from_tick` on.
pub fn queue_commands(battle: &mut Standard1v1Battle, plan: &ScenarioPlan, from_tick: i32) -> Built<()> {
    queue_commands_given(battle, plan, from_tick, i32::MIN..i32::MAX)
}

/// `queue_commands` for the commands given in `given` alone.
pub fn queue_commands_given(
    battle: &mut Standard1v1Battle,
    plan: &ScenarioPlan,
    from_tick: i32,
    given: std::ops::Range<i32>,
) -> Built<()> {
    let plays: BTreeMap<i32, _> = plan.plays.iter().map(|p| (p.index, p)).collect();
    let abilities: BTreeMap<i32, _> = plan.abilities.iter().map(|a| (a.index, a)).collect();
    let items_given = client_17_456::plays(battle.world.records().tables().version());
    let commands = (plan.plays.len() + plan.abilities.len()) as i32;
    for index in 0..commands {
        let play = plays.get(&index);
        let ability = abilities.get(&index);
        let (run_tick, given_tick) = match (play, ability) {
            (Some(p), _) => (p.run_tick, p.given_tick),
            (None, Some(a)) => (a.run_tick, a.given_tick),
            (None, None) => panic!("the plan gives no command {index}"),
        };
        if run_tick < from_tick || !given.contains(&given_tick) {
            continue;
        }
        let name = format!("cmd{index}");
        let Some(play) = play else {
            let a = ability.expect("an ability command");
            battle.use_ability_given(a.given_tick, a.run_tick, a.side, a.object_id, &name);
            continue;
        };
        if items_given && play.option.is_none() {
            let repeats = play.repeats.as_ref().map(|r| r.name.clone());
            battle.give_item(&name, GivenItem { field: ReplayScenario::evolution_field(play.item), repeats });
        }
        if play.repeats.is_some() {
            let p = play;
            battle.play_mirror_given(p.given_tick, p.run_tick, &p.card, p.level, p.side, p.x, p.y, &name);
        } else if let Some(new_spell) = &play.augmented {
            let (p, cost) = (play, ReplayScenario::item_cost(play.item));
            battle.play_augmented(p.given_tick, p.run_tick, (&p.card, new_spell, cost), p.level, p.side, p.x, p.y, &name);
        } else if let Some(option) = &play.option {
            let p = play;
            battle.play_variant_given(
                p.given_tick, p.run_tick, &p.card, option.index, p.level, p.side, p.x, p.y, &name,
            );
        } else {
            battle.world.records().card(&play.card)?;
            battle.play(play.given_tick, play.run_tick, &play.card, play.level, play.side, play.x, play.y, &name);
        }
    }
    for (i, s) in plan.augment_selections.iter().enumerate() {
        if s.run_tick >= from_tick && given.contains(&s.given_tick) {
            battle.select_augment(s.run_tick, s.side, s.index, &format!("select{i}"));
        }
    }
    Ok(())
}

/// Checks each play run since `checked` against the item the plan gives it; returns the new count.
pub fn check_items(
    battle: &Standard1v1Battle,
    plan: &ScenarioPlan,
    checked: usize,
) -> Result<usize, UnsupportedScenario> {
    let run = &battle.book.plays;
    if checked == run.len() {
        return Ok(checked);
    }
    let planned: BTreeMap<String, _> = plan.plays.iter().map(|p| (format!("cmd{}", p.index), p)).collect();
    let client_17_456 = client_17_456::plays(battle.world.records().tables().version());
    for play in &run[checked..] {
        let Some(given) = planned.get(&play.name) else {
            panic!("the battle ran a play the scenario does not give: {play:?}");
        };
        if given.repeats.is_some() {
            ReplayScenario::check_mirror_item(given, play.mirror.as_ref(), client_17_456)?;
            continue;
        }
        if given.option.is_some() {
            ReplayScenario::check_variant_item(given, play.variant.as_ref())?;
            continue;
        }
        let deck = &plan.decks[given.side as usize];
        let Some(deck_index) = deck.iter().position(|c| *c == given.card) else {
            return Err(UnsupportedScenario::new(
                format!("diverged: {} is not in side {}'s deck", given.card, given.side),
                play.name.clone(),
            ));
        };
        let flags = plan.slot_flags[given.side as usize][deck_index];
        ReplayScenario::check_item(given, flags, play.evolution.as_ref(), client_17_456)?;
    }
    Ok(run.len())
}
