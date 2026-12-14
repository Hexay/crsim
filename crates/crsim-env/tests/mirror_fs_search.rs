//! A replayed Mirror's fs is the card the giving searches with, whatever the king played last.
//! Needs the 17.456 tables (CRSIM_TABLES_17456, default ~/.crsim/tables/17.456.261209); skipped without them.

use std::path::PathBuf;
use std::sync::Arc;

use crsim_core::battle::unit::standard1v1_battle::GivenItem;
use crsim_env::config::EnvConfig;
use crsim_env::env::Env;
use crsim_env::ladder::{ResetArgs, Shared};
use crsim_tables::battle::data::game_tables::GameTables;

const DECK: [&str; 8] = ["Mirror", "BattleRam", "Snowball", "Knight", "Archer", "Arrows", "Giant", "Musketeer"];
const MIRROR: i32 = 0;
const SNOWBALL: i32 = 2;

fn shared() -> Option<Arc<Shared>> {
    let dir = std::env::var("CRSIM_TABLES_17456").map(PathBuf::from).unwrap_or_else(|_| {
        PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".crsim/tables/17.456.261209")
    });
    if !dir.is_dir() {
        eprintln!("skipped: no game tables at {}", dir.display());
        return None;
    }
    let tables = Arc::new(GameTables::load(&dir).expect("tables load"));
    Some(Shared::new(tables, EnvConfig::default()).expect("a config"))
}

fn slot_of(env: &Env, deck_index: i32) -> Option<i32> {
    let side = env.ladder().battle().ladder().expect("a match").side(1);
    side.hand.slots().iter().position(|&i| i == deck_index).map(|k| k as i32)
}

fn elixir(env: &Env) -> i32 {
    env.ladder().battle().ladder().expect("a match").side(1).whole_elixir()
}

/// Side 1 plays 2 elixir cards: first whatever brings the Mirror into hand, then the Snowball, its king's last card.
fn mirror_after_a_snowball(shared: &Arc<Shared>) -> (Env, i32) {
    let deck: Vec<String> = DECK.iter().map(|c| (*c).to_owned()).collect();
    let mut env = Env::new(shared.clone());
    let args = ResetArgs { seed: 1, decks: [deck.clone(), deck], slots: [vec![0; 8], vec![0; 8]], setups: [None, None] };
    env.reset(&args).expect("a reset");
    let mut snowball_played = false;
    for _ in 0..4000 {
        if snowball_played && elixir(&env) >= 8 {
            let slot = slot_of(&env, MIRROR).expect("the Mirror in hand");
            return (env, slot);
        }
        let mirror_in_hand = slot_of(&env, MIRROR).is_some();
        let want = if mirror_in_hand && !snowball_played {
            slot_of(&env, SNOWBALL)
        } else if !mirror_in_hand {
            let side = env.ladder().battle().ladder().expect("a match").side(1);
            side.hand.slots().iter().position(|&i| i != MIRROR && i != SNOWBALL).map(|k| k as i32)
        } else {
            None
        };
        if let Some(slot) = want.filter(|_| elixir(&env) >= 6) {
            let ladder = env.ladder_mut();
            let name = ladder.next_command_name();
            let giving = ladder.give_play(1, slot, 9500, 25500, &name).expect("a modelled giving");
            snowball_played |= mirror_in_hand && giving.given();
        }
        env.step(0, 0);
    }
    panic!("side 1 never held the Mirror after a Snowball");
}

#[test]
fn a_replayed_mirror_searches_with_its_fs_card() {
    let Some(shared) = shared() else { return };
    let (mut env, slot) = mirror_after_a_snowball(&shared);
    let ladder = env.ladder_mut();
    let name = ladder.next_command_name();
    ladder.battle_mut().give_item(&name, GivenItem { field: 0, repeats: Some("BattleRam".to_owned()) });
    // A Snowball search lands on a tile centre (17500); only BattleRam's side-1 symmetrical snap gives 17499.
    let giving = ladder.give_play(1, slot, 15500, 17499, &name).expect("a modelled giving");
    assert!(giving.given(), "{giving:?}");
    assert_eq!((giving.x, giving.y, giving.cost), (15500, 17499, 5));
}
