//! `_crsim.Bots`: crsim-bot's scripted players (heuristic, planner) as opponents on a vector's battles.
//! One policy per (battle, seat), rebuilt on a new episode; acting releases the GIL and runs on the
//! vector's thread count. A bot's play is mapped to the seat-frame env action of its tile, or the nearest
//! open tile of its slot when that one is closed.

use std::collections::HashMap;
use std::sync::Mutex;

use numpy::PyArray1;
use pyo3::prelude::*;

use crsim_bot::belief::Info;
use crsim_bot::game::{Deploy, Game};
use crsim_bot::heuristic::{Heuristic, Knobs};
use crsim_bot::planner::{PlanConfig, Planner};
use crsim_bot::policy::Policy;
use crsim_env::ladder::LadderEnv;
use crsim_env::schema::{self as s, len};
use crsim_search::search::mix;

use crate::value_error;
use crate::vector::VectorEnv;

/// An arena-style name: heuristic, h0, h:KNOBS, planner, p:SPEC.
fn make(name: &str, info: Info, seed: u64) -> Result<Box<dyn Policy>, String> {
    let planner = |cfg: PlanConfig| -> Result<Box<dyn Policy>, String> {
        if cfg.opp_tables {
            return Err(format!("{name}: opp_tables needs a plays model, not served here"));
        }
        Ok(Box::new(Planner::new(cfg.rollout, cfg, info, seed)))
    };
    match name {
        "heuristic" => Ok(Box::new(Heuristic::new(Knobs::all(), info))),
        "h0" => Ok(Box::new(Heuristic::new(Knobs::none(), info))),
        "planner" => planner(PlanConfig::default()),
        n if n.starts_with("p:") => planner(PlanConfig::parse(&n[2..])?),
        n if n.starts_with("h:") => Ok(Box::new(Heuristic::new(Knobs::parse(&n[2..])?, info))),
        other => Err(format!("unknown bot {other}: heuristic, h0, h:KNOBS, planner or p:SPEC")),
    }
}

struct Bot {
    episode: i32,
    tick: i32,
    policy: Box<dyn Policy>,
}

/// The deck indices of `side`'s cards its enemy has seen played (Game's `played`).
fn seen_indices(env: &LadderEnv, side: i32) -> Vec<i32> {
    let deck = &env.decks()[side as usize];
    env.enemy_seen(1 - side).iter().filter_map(|c| deck.iter().position(|d| d == c).map(|i| i as i32)).collect()
}

/// The env action of a bot's play for `seat`: its tile if open, else the slot's nearest open tile; 0 for none.
fn action_of(d: Deploy, seat: i32, mask: &[u8]) -> (i32, bool) {
    let col = (s::to_seat_x(seat, d.x) / s::TILE_UNITS).clamp(0, s::COLS - 1);
    let row = (s::to_seat_y(seat, d.y) / s::TILE_UNITS).clamp(0, s::ROWS - 1);
    let base = 1 + d.slot * s::TILES;
    let exact = base + row * s::COLS + col;
    if mask[exact as usize] == 1 {
        return (exact, false);
    }
    let dist = |t: i32| (t / s::COLS - row).pow(2) + (t % s::COLS - col).pow(2);
    let nearest = (0..s::TILES).filter(|&t| mask[(base + t) as usize] == 1).min_by_key(|&t| (dist(t), t));
    (nearest.map_or(s::WAIT, |t| base + t), true)
}

fn act_one(bot: &mut Bot, env: &LadderEnv, seat: i32, mask: &[u8]) -> (i32, bool) {
    let played = [seen_indices(env, 0), seen_indices(env, 1)];
    let game = Game::wrap(env.battle().clone(), env.deck_levels(), played);
    match bot.policy.act(&game, seat) {
        Some(d) => action_of(d, seat, mask),
        None => (s::WAIT, false),
    }
}

#[pyclass(module = "crsim._crsim")]
pub struct Bots {
    name: String,
    info: Info,
    seed: u64,
    /// A Mutex only to make the pyclass Sync (policies are Send, not Sync); `act` takes `&mut self`.
    bots: Mutex<HashMap<(usize, i32), Bot>>,
    /// Plays moved to another tile (or dropped to a wait) because the bot's own tile was closed.
    #[pyo3(get)]
    snapped: u64,
}

#[pymethods]
impl Bots {
    #[new]
    #[pyo3(signature = (name, info="revealed", seed=0))]
    fn new(name: &str, info: &str, seed: u64) -> PyResult<Self> {
        let info = Info::parse(info).map_err(value_error)?;
        make(name, info, seed).map_err(value_error)?;
        Ok(Bots { name: name.to_owned(), info, seed, bots: Mutex::default(), snapped: 0 })
    }

    /// Env actions `[R]` for battles `envs` played as `seats`; a finished battle waits.
    fn act<'py>(
        &mut self,
        py: Python<'py>,
        vector: &Bound<'py, VectorEnv>,
        envs: Vec<usize>,
        seats: Vec<i32>,
    ) -> PyResult<Bound<'py, PyArray1<i32>>> {
        if envs.len() != seats.len() {
            return Err(value_error(format!("{} envs and {} seats", envs.len(), seats.len())));
        }
        let mut asked = std::collections::HashSet::new();
        if !envs.iter().zip(&seats).all(|(&i, &seat)| asked.insert((i, seat))) {
            return Err(value_error("a (battle, seat) is asked twice in one call"));
        }
        let this = vector.borrow();
        let vec = this.vec_env();
        let bots = self.bots.get_mut().map_err(|_| value_error("a bot panicked in an earlier call"))?;
        let mut jobs = Vec::with_capacity(envs.len());
        for (&i, &seat) in envs.iter().zip(&seats) {
            if i >= vec.count() || !(0..2).contains(&seat) {
                return Err(value_error(format!("no battle {i} seat {seat} in {}", vec.count())));
            }
            let (episode, tick) = (vec.slot(i).episode_seed, vec.env(i).tick());
            let bot = match bots.remove(&(i, seat)) {
                Some(b) if b.episode == episode && b.tick <= tick => b,
                _ => {
                    let seed = mix(&[self.seed, i as u64, seat as u64, episode as u64]);
                    Bot { episode, tick, policy: make(&self.name, self.info, seed).map_err(value_error)? }
                }
            };
            jobs.push((i, seat, Bot { tick, ..bot }, (s::WAIT, false)));
        }
        let threads = vec.threads().max(1);
        py.detach(|| {
            let chunk = jobs.len().div_ceil(threads).max(1);
            std::thread::scope(|scope| {
                for part in jobs.chunks_mut(chunk) {
                    scope.spawn(move || {
                        for (i, seat, bot, out) in part.iter_mut() {
                            let env = vec.env(*i);
                            if env.started() && !env.done() {
                                let at = (*i * 2 + *seat as usize) * len::ACTIONS;
                                *out = act_one(bot, env, *seat, &vec.masks[at..at + len::ACTIONS]);
                            }
                        }
                    });
                }
            });
        });
        let mut actions = Vec::with_capacity(jobs.len());
        for (i, seat, bot, (action, snapped)) in jobs {
            self.snapped += u64::from(snapped);
            actions.push(action);
            bots.insert((i, seat), bot);
        }
        Ok(PyArray1::from_vec(py, actions))
    }
}
