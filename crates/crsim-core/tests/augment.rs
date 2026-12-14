//! The Augment component's schedule on a synthetic config: a wave's draws, its 195 paused steps with the
//! resolution on the 169th, the selected candidate or candidate 0, and the deck card's swap.

use crsim_core::battle::battle_random::BattleRandom;
use crsim_core::battle::r#match::augment::config::{AugmentConfig, AugmentRow, Draw, Wave};
use crsim_core::battle::r#match::augment::{Applied, Augment};

fn row(name: &str, rarity: usize, old: &str) -> AugmentRow {
    AugmentRow { name: name.into(), rarity, weight: 10, old_spell: Some(old.into()), new_spell: format!("{old}_{name}") }
}

/// MegaDraft's timing (WaveSelectionTimeLimitS 7, PauseAfterAugmentSelectionMS 1300) with one wave at tick 80.
fn config() -> AugmentConfig {
    AugmentConfig {
        waves: vec![Wave { start_ticks: 80, weights: [80, 20, 0, 0], allow_previously_shown: false }],
        rows: vec![row("a", 0, "Knight"), row("b", 0, "Archers"), row("c", 1, "Knight"), row("d", 0, "Zap")],
        candidates: 2,
        timer: 170,
        pause: 196,
        pause_after: 26,
        king_percent: 200,
        princess_percent: 200,
        draw: Draw::default(),
    }
}

/// Steps the component from battle tick `from` until the pause ends; the paused steps and what resolved on which.
fn run(augment: &mut Augment, random: &mut BattleRandom, t: i32) -> (i32, Vec<(i32, Applied)>) {
    let mut resolved: Vec<(i32, Applied)> = augment.step(t, random).unwrap().into_iter().map(|a| (0, a)).collect();
    let mut paused = 0;
    while augment.paused() {
        paused += 1;
        resolved.extend(augment.paused_step().unwrap().into_iter().map(|a| (paused, a)));
    }
    (paused, resolved)
}

#[test]
fn a_wave_pauses_195_steps_and_resolves_on_the_169th() {
    let decks = vec![vec!["Knight".to_owned(), "Archers".to_owned()], vec!["Knight".to_owned(), "Zap".to_owned()]];
    let mut augment = Augment::start(config(), &decks).unwrap();
    let mut random = BattleRandom::new(12345);
    assert!(augment.step(79, &mut random).unwrap().is_empty());
    assert!(!augment.paused());
    augment.select(1, 1);
    let (paused, resolved) = run(&mut augment, &mut random, 80);
    assert_eq!(paused, 195);
    assert_eq!(augment.paused_steps(), 195);
    assert_eq!(resolved.len(), 2);
    assert!(resolved.iter().all(|(step, _)| *step == 169));
    for (_, a) in &resolved {
        assert!(augment.family(&a.card).contains(&a.new_spell.as_str()));
    }
}

#[test]
fn a_family_is_the_base_card_and_its_augments() {
    let augment = Augment::start(config(), &[vec!["Knight".to_owned()]]).unwrap();
    assert_eq!(augment.family("Knight"), ["Knight", "Knight_a", "Knight_c"]);
    assert_eq!(augment.family("Knight_c"), ["Knight", "Knight_a", "Knight_c"]);
    assert_eq!(augment.family("Zap_d"), ["Zap", "Zap_d"]);
    assert_eq!(augment.family("Giant"), ["Giant"]);
}

#[test]
fn a_skipped_offer_grants_every_candidate_of_the_next() {
    let mut config = config();
    config.waves.push(Wave { start_ticks: 90, allow_previously_shown: true, ..config.waves[0].clone() });
    config.draw = Draw { same_variety: true, skip_waves: 1, ..Draw::default() };
    let decks = vec![vec!["Knight".to_owned(), "Archers".to_owned(), "Zap".to_owned()]; 2];
    let mut augment = Augment::start(config, &decks).unwrap();
    let mut random = BattleRandom::new(3);
    let mut wave = |t: i32, side: usize| {
        let mut resolved = augment.step(t, &mut random).unwrap();
        augment.select(side, 2);
        while augment.paused() {
            resolved.extend(augment.paused_step().unwrap());
        }
        resolved
    };
    let first = wave(80, 0);
    assert!(first.iter().all(|a| a.side == 1));
    let second = wave(90, 1);
    assert_eq!(second.iter().filter(|a| a.side == 0).count(), 2);
    assert_eq!(second.iter().filter(|a| a.side == 1).count(), 1);
}

#[test]
fn a_selection_before_the_wave_opens_is_reset() {
    let decks = vec![vec!["Knight".to_owned(), "Archers".to_owned()]; 2];
    let mut first = Augment::start(config(), &decks).unwrap();
    let mut second = Augment::start(config(), &decks).unwrap();
    second.select(0, 1);
    let (_, a) = run(&mut first, &mut BattleRandom::new(7), 80);
    let (_, b) = run(&mut second, &mut BattleRandom::new(7), 80);
    assert_eq!(a, b);
}
