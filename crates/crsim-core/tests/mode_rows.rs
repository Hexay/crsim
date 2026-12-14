//! The game mode rows crsim plays from native evidence alone: the spawn modes (VERIFIED_MODE_SPAWNS),
//! the predefined-deck modes (VERIFIED_PREDEFINED_DECKS), Draft (verified_draft) and Heist
//! (verified_heist), on the crafted 16.635.8 references.

mod replay_support;

use crsim_core::battle::r#match::ladder_match::GAME_MODE;
use crsim_core::battle::replay::replay_battle;
use crsim_core::battle::replay::replay_scenario::GAME_MODES;
use crsim_core::battle::unit::standard1v1_battle::Standard1v1Battle;
use replay_support::*;
use serde_json::{Value, json};

fn crafted(case: &str) -> Option<Value> {
    recorded_or_skip(&format!("references/16.635.8-crafted/battles/20261129-{case}/scenario.json"))
}

fn built(s: &Value) -> Standard1v1Battle {
    assert!(survey(s).is_empty(), "{:?}", survey(s));
    replay_battle::build(tables(), &translate(s).expect("plan")).expect("battle")
}

/// (side, x, y) of every `row` character after `steps` steps.
fn units(battle: &mut Standard1v1Battle, steps: usize, row: &str) -> Vec<(i32, i32, i32)> {
    for _ in 0..steps {
        battle.step();
    }
    let w = &battle.world;
    let mut found: Vec<_> = w.holder.entities().iter().map(|&e| &w.we(e).view)
        .filter(|v| v.name == row).map(|v| (v.side, v.x, v.y)).collect();
    found.sort();
    found
}

#[test]
fn f8_spawns_each_wave_on_alternating_lanes_for_both_sides() {
    // 113025: Bandit (same side) first seen at 80, next at 240 on the other lane.
    let (Some(bandit), Some(rascals)) = (crafted("113025"), crafted("115025")) else { return };
    let mut bandit = built(&bandit);
    assert!(units(&mut bandit, 79, "Assassin").is_empty());
    assert_eq!(units(&mut bandit, 1, "Assassin"), [(0, 4500, 1000), (1, 4500, 31000)]);
    // 115025: Rascals mirror side 0's lane; first wave at 160.
    let mut rascals = built(&rascals);
    assert_eq!(units(&mut rascals, 160, "RascalGirl"), [(0, 13500, 1000), (1, 4500, 31000)]);
}

#[test]
fn f8_spreads_a_wave_by_one_push_step_at_creation() {
    // 120221 native: the wave of 4 from 1300 stands at y 1300/550/1000/900 at 1303.
    let Some(s) = crafted("120221") else { return };
    let mut wbs = built(&s);
    let wave: Vec<_> = units(&mut wbs, 1303, "Wallbreaker").into_iter()
        .filter(|&(side, x, y)| side == 0 && x == 13500 && y < 2000).map(|u| u.2).collect();
    assert_eq!(wave, [550, 900, 1000, 1300]);
}

#[test]
fn f8_refuses_a_spawn_mode_with_no_native_case() {
    let Some(mut s) = crafted("120221") else { return };
    let guards = tables().table(GAME_MODES).unwrap().row("RampUpElixirSpawnGuardsMode_Ladder").unwrap().index();
    *at(&mut s, "/battle/gamemode") = json!(72_000_000 + guards);
    let found: Vec<String> = survey(&s).into_iter().map(|r| r.feature).collect();
    assert!(found.iter().any(|f| f.contains("RampUpElixirSpawnGuardsMode_Ladder, whose SpawnCharacter")), "{found:?}");
    let ladder = tables().table(GAME_MODES).unwrap().row(GAME_MODE).unwrap().index();
    *at(&mut s, "/battle/gamemode") = json!(72_000_000 + ladder);
    assert!(survey(&s).is_empty());
}

#[test]
fn f5_plays_classic_decks_at_its_rows_cooldown_and_deals_mirror_decks_in_order() {
    // 115424: a play at 105 is dropped under the row's 6000 ms; 120448 (Ladder) deploys it at 106.
    let (Some(classic), Some(mirror)) = (crafted("115424"), crafted("115636")) else { return };
    let classic = built(&classic);
    assert_eq!(classic.ladder().expect("match").start_cooldown_ticks, 120);
    let mirror = built(&mirror);
    let m = mirror.ladder().expect("match");
    assert_eq!([m.side(0).hand.slots(), m.side(1).hand.slots()], [[0, 1, 2, 3], [0, 1, 2, 3]]);
}

#[test]
fn f10_runs_a_draft_after_its_phase_and_redeals_at_the_first_step() {
    // 115841 native: the Knight given at replay tick 798 deploys at battle tick 76; hands re-deal at step 1.
    let Some(s) = crafted("115841") else { return };
    let plan = translate(&s).expect("plan");
    assert_eq!((plan.plays[0].run_tick, plan.plays[0].card.as_str()), (76, "Knight"));
    let mut draft = built(&s);
    let hands = |b: &Standard1v1Battle| {
        let m = b.ladder().expect("match");
        [m.side(0).hand.slots(), m.side(1).hand.slots()]
    };
    assert_eq!(hands(&draft), [[0, 7, 2, 1], [0, 7, 6, 4]]);
    assert_eq!(draft.ladder().expect("match").start_cooldown_ticks, 0);
    draft.step();
    assert_eq!(hands(&draft), [[1, 2, 4, 6], [0, 4, 5, 2]]);
}

#[test]
fn heist_stands_its_storage_in_each_sides_towers() {
    // Natives place one HeistStorage a side at the king cell, no princess towers.
    let Some(mut s) = recorded_or_skip("references/16.635.8/battles/20261128-124018/scenario.json") else {
        return;
    };
    let heist = tables().table(GAME_MODES).unwrap().row("Heist_Friendly").unwrap().index();
    *at(&mut s, "/battle/gamemode") = json!(72_000_000 + heist);
    let battle = built(&s);
    let w = &battle.world;
    let towers: Vec<_> = w.holder.entities().iter().filter(|&&e| w.as_tower(e).is_some())
        .map(|&e| (w.we(e).view.name.clone(), w.we(e).view.side, w.we(e).view.x, w.we(e).view.y)).collect();
    let storage = |side, y| (format!("HeistStorage_{side}_0"), side, 9000, y);
    assert_eq!(towers, [storage(0, 3000), storage(1, 29000)]);
}
