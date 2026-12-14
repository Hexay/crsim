//! crsim-watch --tables DIR --model plays.jsonl [--seed S] [--deck DECK]
//! One game, the count-table player (side 0) against the heuristic (side 1), printed play by play: tick, side,
//! card, side-local position, free elixir, the unit it answers, refusal; towers every 20 s. For eyeballing what
//! a policy does, not for measuring (crsim-arena).

use std::path::PathBuf;
use std::sync::Arc;

use crsim_bot::belief::Info;
use crsim_bot::decks;
use crsim_bot::game::{Game, TICKS_PER_SECOND};
use crsim_bot::heuristic::{Heuristic, Knobs};
use crsim_bot::oppmodel::policy::TablePolicy;
use crsim_bot::oppmodel::situation::Situation;
use crsim_bot::oppmodel::tables::{CountTables, Weighting};
use crsim_bot::perception;
use crsim_bot::policy::Policy;
use crsim_tables::battle::data::game_tables::GameTables;

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let get = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let tables = Arc::new(GameTables::load(&PathBuf::from(get("--tables").ok_or("--tables DIR")?)).map_err(|e| format!("{e:?}"))?);
    let model = Arc::new(CountTables::load(&get("--model").ok_or("--model plays.jsonl")?, &Weighting::parse("all")?)?);
    let seed: u64 = get("--seed").map_or(Ok(1), |s| s.parse().map_err(|e| format!("--seed: {e}")))?;
    let deck = decks::parse(&get("--deck").unwrap_or_else(|| "starter".into())).remove(0).1;
    let mut game = Game::ladder(&tables, &[deck.clone(), deck], seed as i32, 11)?;
    let mut policies: [Box<dyn Policy>; 2] =
        [Box::new(TablePolicy::new(model, seed)), Box::new(Heuristic::new(Knobs::all(), Info::Revealed))];
    let values = perception::unit_values(&game);
    while !game.is_over() && game.tick() < 400 * TICKS_PER_SECOND {
        for (side, policy) in (0..).zip(policies.iter_mut()) {
            if game.decided() {
                break;
            }
            let Some(d) = policy.act(&game, side) else { continue };
            let s = Situation::of(&game, side, &values);
            let name = game.card(side, game.hand(side)[d.slot as usize]).name.clone();
            let elixir = game.free_elixir(side);
            let given = game.deploy(side, d);
            println!(
                "{:>5} s{side} {name:<14} at ({:>5}, {:>5}) elixir {elixir:>2} vs {:<16} {:?}",
                game.tick(),
                d.x,
                game.mirror_y(side, d.y),
                s.threat_unit.as_deref().unwrap_or("-"),
                given.refusal
            );
        }
        game.step();
        if game.tick() % (20 * TICKS_PER_SECOND) == 0 {
            let towers: Vec<String> = game.towers().iter().map(|t| format!("s{}{} {}", t.side, if t.king { "K" } else { "" }, t.hp)).collect();
            println!("      towers: {}", towers.join(", "));
        }
    }
    println!("winner {} crowns {} - {}", game.winner(), game.crowns(0), game.crowns(1));
    Ok(())
}
