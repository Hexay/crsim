//! The BarbarianKing's Rage quest counted on a stand-in host, side 0's king tower, under the 17.456
//! tables (the King itself refuses as a new card): which plays it hears, its 4th, and its stop.

use crate::battle::action::action_holder;
use crate::battle::replay::scenario_plan::ScenarioPlan;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::standard1v1_battle::{PLAY_DELAY_TICKS, Standard1v1Battle};
use crate::battle::unit::world_entity;
use crate::pathfinding::grid_entities::EntityRef;
use crate::test_support::tables_17456;

const PROGRESS: &str = "BarbarianKing_Rage_Quest_Progress";
const RAGE: &str = "BarbarianKing_Rage_Buff";

fn steps(b: &mut Standard1v1Battle, n: i32) {
    (0..n).for_each(|_| b.step());
}

/// Starts the quest on side 0's king as a starting action is started; answers the host.
fn quest_on_king(b: &mut Standard1v1Battle) -> EntityRef {
    let king = b.world.king_tower(0).expect("side 0's king");
    let quest = world_entity::build_action(&mut b.world, king, "BarbarianKing_Start_Group");
    let holder = world_entity::action_holder(&mut b.world, king);
    action_holder::schedule_caused(&mut b.world, holder, quest, action_holder::OWN_DELAY, false, Some(holder));
    steps(b, 2);
    king
}

fn progress(w: &BattleWorld, host: EntityRef) -> i32 {
    let key = w.variable_key(PROGRESS).expect("the 17.456 tables declare the quest");
    world_entity::variable(w, host, key)
}

/// Plays `card` for `side` now and steps past its run; answers the quest's progress.
fn play(b: &mut Standard1v1Battle, host: EntityRef, card: &str, side: i32, y: i32, name: &str) -> i32 {
    let given = b.world.tick();
    b.play(given, given + PLAY_DELAY_TICKS, card, 11, side, 9500, y, name);
    steps(b, PLAY_DELAY_TICKS + 3);
    progress(&b.world, host)
}

#[test]
fn the_quest_counts_every_enemy_play_and_stops_at_its_fourth() {
    let Some((tables, _)) = tables_17456() else { return };
    let mut b = Standard1v1Battle::standard(tables).expect("a 17.456 battle");
    let king = quest_on_king(&mut b);
    assert_eq!(progress(&b.world, king), 0);
    assert_eq!(play(&mut b, king, "Zap", 1, 9500, "spell"), 1, "an enemy spell counts");
    assert_eq!(play(&mut b, king, "Cannon", 1, 24500, "building"), 2, "an enemy building counts");
    assert_eq!(play(&mut b, king, "Archer", 0, 7500, "own"), 2, "the owner's side does not count");
    b.world.card_played(1, "Archer", "Mirror", false);
    steps(&mut b, 3);
    assert_eq!(progress(&b.world, king), 3, "a Mirror counts once, as its repeated card");
    assert!(!b.world.we(king).buffs.carries(RAGE));
    assert_eq!(play(&mut b, king, "Knight", 1, 24500, "fourth"), 4);
    assert!(b.world.we(king).buffs.carries(RAGE), "the 4th enemy play applies the Rage");
    assert_eq!(play(&mut b, king, "Zap", 1, 9500, "after"), 4, "ForceStopIfTrue ended the quest");
}

#[test]
fn a_play_the_match_refuses_is_not_heard() {
    let Some((tables, _)) = tables_17456() else { return };
    let mut b = Standard1v1Battle::standard(tables).expect("a 17.456 battle");
    let deck: Vec<String> = ["Golem", "Pekka", "MegaKnight", "LavaHound", "Knight", "Archer", "Zap", "Cannon"]
        .iter()
        .map(|c| (*c).to_owned())
        .collect();
    let decks = [deck.clone(), deck];
    let slots = vec![vec![0; 8]; 2];
    b.start_ladder_match(&decks, [0, 0], &slots, &ScenarioPlan::none_excluded()).expect("a match");
    let king = quest_on_king(&mut b);
    assert_eq!(play(&mut b, king, "Golem", 1, 24500, "refused"), 0, "8 elixir at the start is refused");
    b.world.card_played(1, "Knight", "Knight", false);
    steps(&mut b, 3);
    assert_eq!(progress(&b.world, king), 1, "the same quest hears a play the match places");
}
