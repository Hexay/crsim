//! A replay stepped through crsim into what the opponent model learns from: per side, how often a think tick
//! in each situation key led to a play (timing), and for every play its situation, hand, card and placement.
//! One JSON line per replay; format at `to_json`.

use std::sync::Arc;

use crsim_tables::battle::data::game_tables::GameTables;
use serde_json::{Value, json};

use super::situation::{KEYS, Situation};
use crate::game::Game;
use crate::{perception, replay_game};

/// A think tick every this many ticks, as the heuristic's cadence.
pub const THINK_TICKS: i32 = 5;
const END_SLACK: i32 = 300;
/// As crsim-corpus: a faithful replay ends within this many ticks of the document's endTick.
const DESYNC_TICKS: i32 = 30;

pub struct PlayRecord {
    pub side: i32,
    pub tick: i32,
    pub situation: Situation,
    pub elixir: i32,
    /// Names of the playable hand cards when the play was given (the played one included).
    pub hand: Vec<String>,
    pub card: String,
    /// Side-local placement, x canonical (Situation::canon_x).
    pub x: i32,
    pub y: i32,
}

pub struct ReplayRecord {
    pub trophies: [i64; 2],
    pub winner: i32,
    /// Per side and key: [think ticks, think ticks with a play given in their window].
    pub timing: [Vec<[u32; 2]>; 2],
    pub plays: Vec<PlayRecord>,
}

pub fn extract(tables: &Arc<GameTables>, doc: &Value) -> Result<ReplayRecord, String> {
    extract_with(tables, doc, |_, _| {})
}

/// `extract`, calling `on_play` with the game as each play is given (before the battle steps on).
pub fn extract_with(
    tables: &Arc<GameTables>,
    doc: &Value,
    mut on_play: impl FnMut(&Game, &PlayRecord),
) -> Result<ReplayRecord, String> {
    let (mut game, plan) = replay_game::replay_start(tables, doc)?;
    let values = perception::unit_values(&game);
    let mut plays: Vec<_> = plan.plays.iter().collect();
    plays.sort_by_key(|p| p.given_tick);
    let end = doc["endTick"].as_i64().unwrap_or(0) as i32 + END_SLACK;
    let mut timing = [vec![[0u32; 2]; KEYS], vec![[0u32; 2]; KEYS]];
    let mut out = Vec::with_capacity(plays.len());
    let mut next = 0;
    while !game.is_over() && game.tick() < end {
        let t = game.tick();
        if t % THINK_TICKS == 0 {
            for side in 0..2 {
                let key = Situation::of(&game, side, &values).key as usize;
                let played = plays[next..].iter().any(|p| p.side == side && p.given_tick < t + THINK_TICKS);
                timing[side as usize][key][0] += 1;
                timing[side as usize][key][1] += u32::from(played);
            }
        }
        while next < plays.len() && plays[next].given_tick <= t {
            let p = plays[next];
            let situation = Situation::of(&game, p.side, &values);
            let rec = PlayRecord {
                side: p.side,
                tick: t,
                elixir: game.free_elixir(p.side),
                hand: hand_names(&game, p.side),
                card: p.card.clone(),
                x: situation.canon_x(p.x),
                y: game.mirror_y(p.side, p.y),
                situation,
            };
            on_play(&game, &rec);
            out.push(rec);
            next += 1;
        }
        game.step();
    }
    let doc_end = end - END_SLACK;
    if !game.is_over() || (game.tick() - doc_end).abs() > DESYNC_TICKS {
        return Err(format!("desync: sim ended at {} (replay {doc_end})", game.tick()));
    }
    let trophy = |i: usize| doc["battle"][format!("avatar{i}")]["scr"].as_i64().unwrap_or(-1);
    Ok(ReplayRecord { trophies: [trophy(0), trophy(1)], winner: game.winner(), timing, plays: out })
}

fn hand_names(game: &Game, side: i32) -> Vec<String> {
    (0..4).filter_map(|slot| game.playable(side, slot).map(|c| c.name.clone())).collect()
}

impl ReplayRecord {
    /// {trophies, winner, timing: [[[key, thinks, plays], ..] per side], plays: [{side, tick, key, vec, threat,
    /// threat_unit, elixir, hand, card, x, y}]}; timing lists only keys that occurred.
    pub fn to_json(&self, file: &str) -> Value {
        let timing: Vec<Vec<[u32; 3]>> = self
            .timing
            .iter()
            .map(|t| (0..).zip(t).filter(|(_, c)| c[0] > 0).map(|(k, c)| [k, c[0], c[1]]).collect())
            .collect();
        let plays: Vec<Value> = self
            .plays
            .iter()
            .map(|p| {
                json!({"side": p.side, "tick": p.tick, "key": p.situation.key, "vec": p.situation.vec.to_vec(),
                       "threat": p.situation.threat.map(|(x, y)| [x, y]), "threat_unit": p.situation.threat_unit,
                       "elixir": p.elixir, "hand": p.hand,
                       "card": p.card, "x": p.x, "y": p.y})
            })
            .collect();
        json!({"file": file, "trophies": self.trophies, "winner": self.winner, "timing": timing, "plays": plays})
    }
}
