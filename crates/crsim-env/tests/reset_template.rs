//! A reset clones the env's template battle (ladder/template.rs). Two envs take the same resets and
//! actions, one keeping its template, one forgetting it before every reset (the battle built anew, record
//! caches cold): their arrays must match at every decision and their battle state at every 40th and the last.
//! Decks are drawn from every deck card, with evolution/hero flags and setups (tower selections, levels)
//! mixed in, so templates switch and some resets are refused or fault; both must do so alike.
//! Needs the game tables (CRSIM_TABLES, default ~/.crsim/tables/16.635.8); skipped without them.

use std::path::PathBuf;
use std::sync::Arc;

use sha2::{Digest, Sha256};

use crsim_core::battle::replay::replay_scenario::BUILT_TOWER_SELECTIONS;
use crsim_env::config::{EnvConfig, SideSetup};
use crsim_env::env::Env;
use crsim_env::ladder::{ResetArgs, Shared};
use crsim_env::random::SplittableRandom;
use crsim_env::schema::len::ACTIONS;
use crsim_tables::battle::data::game_tables::GameTables;

/// CRSIM_RESET_CASES overrides it for a long run.
fn resets() -> i32 {
    std::env::var("CRSIM_RESET_CASES").map_or(48, |n| n.parse().expect("CRSIM_RESET_CASES N"))
}

fn shared() -> Option<Arc<Shared>> {
    let dir = std::env::var("CRSIM_TABLES")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".crsim/tables/16.635.8"));
    if !dir.is_dir() {
        eprintln!("skipped: no game tables at {}", dir.display());
        return None;
    }
    let tables = Arc::new(GameTables::load(&dir).expect("tables load"));
    Some(Shared::new(tables, EnvConfig::default()).expect("a config"))
}

fn below(random: &mut SplittableRandom, n: usize) -> usize {
    random.next_int_below(n as i32) as usize
}

fn deck(cards: &[String], random: &mut SplittableRandom) -> (Vec<String>, Vec<i32>) {
    let mut deck: Vec<String> = Vec::new();
    while deck.len() < 8 {
        let card = &cards[below(random, cards.len())];
        if !deck.contains(card) {
            deck.push(card.clone());
        }
    }
    let slots = (0..8).map(|i| if i < 2 && below(random, 3) == 0 { 1 + below(random, 2) as i32 } else { 0 }).collect();
    (deck, slots)
}

fn setup(random: &mut SplittableRandom) -> Option<SideSetup> {
    if below(random, 2) == 0 {
        return None;
    }
    let level = 9 + below(random, 6) as i32;
    Some(SideSetup {
        towers: BUILT_TOWER_SELECTIONS[below(random, BUILT_TOWER_SELECTIONS.len())].to_owned(),
        king_level: level,
        tower_level: level,
        card_levels: (0..8).map(|_| 9 + below(random, 6) as i32).collect(),
    })
}

/// Reset `k`: one of 7 deck pairs, a new 7 every 28 resets (so templates and record caches are reused).
fn args(k: i32, cards: &[String]) -> ResetArgs {
    let mut random = SplittableRandom::new(1000 + i64::from(k % 7 + 7 * (k / 28)));
    let [(d0, s0), (d1, s1)] = [deck(cards, &mut random), deck(cards, &mut random)];
    let mut own = SplittableRandom::new(i64::from(k));
    let setups = if k % 3 == 0 { [None, None] } else { [setup(&mut own), setup(&mut own)] };
    let seed = own.next_int();
    ResetArgs { seed, decks: [d0, d1], slots: [s0, s1], setups }
}

/// The battle's state: its step queue, play book, match (sides, hands, elixir), every slot and the rng.
fn state(env: &Env) -> String {
    let ladder = env.ladder();
    if !ladder.started() {
        return format!("unstarted {:?}", env.fault());
    }
    let b = ladder.battle();
    let w = &b.world;
    let text = format!(
        "{:?}|{:?}|{:?}|{:?}|{}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}",
        b.battle,
        b.book,
        w.ladder,
        w.slots,
        w.random.state(),
        (w.hit_counter, w.projectile_group_counter, w.buff_keys, w.next_instance_serial, w.tick, w.pre_passes),
        (&w.present, &w.arrivals, &w.views, &w.projectiles, &w.known, &w.claims, w.king_towers),
        (&w.variable_keys, &w.variable_starts, &w.game_tag_index, &w.game_tag_masks),
        (&w.data_row_ids, &w.data_row_index, &w.global_numbers),
        (w.match_ended, w.hits_held, w.skip_kamikaze_on_discarded_hit, w.reset_charge_during_pushback),
        (&w.hits, &w.spawns, &w.deaths, &w.deflection),
        (&w.events, &w.contexts, w.active_context, &w.projectile_groups, &w.projectile_chains),
        (&w.holder, &w.locks, &w.mode_spawn, &w.augment),
        (&w.index, &w.costs, &w.movement_globals),
        *w.grid,
    );
    Sha256::digest(text.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

fn draw(mask: &[u8], random: &mut SplittableRandom) -> i32 {
    let open: Vec<i32> = (0..ACTIONS as i32).filter(|&a| mask[a as usize] != 0).collect();
    if open.is_empty() || random.next_int_below(3) != 0 { 0 } else { open[random.next_int_below(open.len() as i32) as usize] }
}

#[test]
fn a_template_reset_plays_as_a_battle_built_anew() {
    let Some(shared) = shared() else { return };
    let cards: Vec<String> =
        shared.vocabulary.names().iter().filter(|c| shared.vocabulary.is_deck_card(c)).cloned().collect();
    let (mut kept, mut anew) = (Env::new(shared.clone()), Env::new(shared));
    let (mut started, mut decisions) = (0, 0);
    let count = resets();
    for k in 0..count {
        let args = args(k, &cards);
        anew.ladder_mut().forget_template();
        assert_eq!(kept.reset(&args), anew.reset(&args), "reset {k}");
        assert!(kept.buffers() == anew.buffers(), "reset {k}: arrays");
        assert_eq!(state(&kept), state(&anew), "reset {k}: state");
        started += i32::from(kept.ladder().started() && kept.fault().is_none());
        let limit = if k % 4 == 0 { usize::MAX } else { 200 };
        let mut random = SplittableRandom::new(i64::from(k) * 31);
        let mut step = 0;
        while !kept.done() && step < limit {
            let (a0, a1) = (draw(kept.mask_of(0), &mut random), draw(kept.mask_of(1), &mut random));
            kept.step(a0, a1);
            anew.step(a0, a1);
            step += 1;
            assert!(kept.buffers() == anew.buffers(), "reset {k} decision {step}: arrays");
            if step % 40 == 0 || kept.done() {
                assert_eq!(state(&kept), state(&anew), "reset {k} decision {step}: state");
            }
        }
        assert_eq!(anew.done(), kept.done());
        decisions += step;
    }
    eprintln!("{count} resets, {started} started without a fault, {decisions} decisions");
    assert!(started >= count / 2, "most resets start a battle: {started}");
}
