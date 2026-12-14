use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use crsim_core::battle::unit::player_commands::Refusal;
use crsim_tables::battle::data::game_tables::GameTables;

use crate::game::{Game, TICKS_PER_SECOND};
use crate::policy::{Factory, Policy, play_tick};

/// Past the longest match (3 min + 2 min overtime + tiebreaker); hitting it counts as a draw.
const MAX_TICKS: i32 = 7 * 60 * TICKS_PER_SECOND;

pub struct Config {
    pub a_deck: Vec<String>,
    /// B's decks, one per seed pair in rotation.
    pub b_decks: Vec<(String, Vec<String>)>,
    pub level: i32,
    pub games: usize,
    pub seed: u64,
    pub threads: usize,
}

/// One game from A's point of view.
#[derive(Clone, Debug, Default)]
pub struct GameResult {
    pub a_side: i32,
    /// Index into `Config::b_decks`.
    pub b_deck: usize,
    /// 1 A won, -1 B won, 0 draw.
    pub score: i32,
    pub crowns: [i32; 2],
    pub ticks: i32,
    pub wasted: [i32; 2],
    pub plays: [u32; 2],
    pub refused: [u32; 2],
    /// A's refusals by reason.
    pub refusals: BTreeMap<String, u32>,
    pub failure: Option<String>,
}

/// Plays `cfg.games` games of A vs B, A taking side 0 on even games, side 1 on odd.
/// Sanity check: a policy against itself must come out at 50%.
pub fn run(tables: &Arc<GameTables>, cfg: &Config, a: &Factory, b: &Factory) -> (Vec<GameResult>, f64) {
    let next = AtomicUsize::new(0);
    let start = Instant::now();
    let mut results: Vec<(usize, GameResult)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..cfg.threads.max(1))
            .map(|_| {
                scope.spawn(|| {
                    let mut out = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        if i >= cfg.games {
                            return out;
                        }
                        out.push((i, play_one(tables, cfg, i, a, b)));
                    }
                })
            })
            .collect();
        workers.into_iter().flat_map(|w| w.join().expect("arena worker")).collect()
    });
    results.sort_by_key(|(i, _)| *i);
    (results.into_iter().map(|(_, r)| r).collect(), start.elapsed().as_secs_f64())
}

fn play_one(tables: &Arc<GameTables>, cfg: &Config, i: usize, a: &Factory, b: &Factory) -> GameResult {
    // Paired seeds: games 2k and 2k+1 share a battle seed with A on each side, cancelling deal luck.
    let a_side = (i % 2) as i32;
    let pair = i / 2;
    let game_seed = cfg.seed.wrapping_add(pair as u64);
    let b_deck = pair % cfg.b_decks.len();
    let (a_deck, b_cards) = (cfg.a_deck.clone(), cfg.b_decks[b_deck].1.clone());
    let decks = if a_side == 0 { [a_deck, b_cards] } else { [b_cards, a_deck] };
    let mut policies: [Box<dyn Policy>; 2] = if a_side == 0 {
        [a(game_seed), b(game_seed ^ 0xB)]
    } else {
        [b(game_seed ^ 0xB), a(game_seed)]
    };
    let mut result = GameResult { a_side, b_deck, ..Default::default() };
    let outcome = catch_unwind(AssertUnwindSafe(|| {
        let mut game = Game::ladder(tables, &decks, game_seed as i32, cfg.level)?;
        while !game.is_over() && game.tick() < MAX_TICKS {
            let [p0, p1] = &mut policies;
            play_tick(&mut game, [p0.as_mut(), p1.as_mut()], |side, given| {
                let k = slot_of(side, a_side);
                result.plays[k] += 1;
                if given.refusal != Refusal::None {
                    result.refused[k] += 1;
                    if k == 0 {
                        *result.refusals.entry(format!("{:?}", given.refusal)).or_default() += 1;
                    }
                }
            });
        }
        Ok::<_, String>(game)
    }));
    match outcome {
        Ok(Ok(mut game)) => {
            for side in 0..2 {
                let k = slot_of(side, a_side);
                result.crowns[k] = game.crowns(side);
                result.wasted[k] = game.side(side).wasted;
            }
            result.ticks = game.tick();
            let winner = game.winner();
            result.score = if winner < 0 { 0 } else if winner == a_side { 1 } else { -1 };
        }
        Ok(Err(e)) => result.failure = Some(e),
        Err(panic) => result.failure = Some(panic_text(&panic)),
    }
    result
}

/// Index into a GameResult's [A, B] pairs for battle side `side`.
fn slot_of(side: i32, a_side: i32) -> usize {
    usize::from(side != a_side)
}

fn panic_text(panic: &Box<dyn std::any::Any + Send>) -> String {
    if let Some(s) = panic.downcast_ref::<String>() {
        return s.clone();
    }
    if let Some(s) = panic.downcast_ref::<&str>() {
        return (*s).to_owned();
    }
    "a non-text panic (crsim Unsupported refusal?)".to_owned()
}
