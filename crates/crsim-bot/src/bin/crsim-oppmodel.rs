//! crsim-oppmodel --tables DIR --plays plays.jsonl [--weight all|TARGET/BAND] [--low TROPHIES] [--k N]
//!                [--train-frac F]   (train on the first F of the training split: a learning curve)
//! Builds count tables on the training split (files whose hash % 5 != 0), then scores the held-out fifth against
//! uniform and the heuristic: card top-1 and log-loss given the hand, placement distance in tiles given the card,
//! and per-think-tick timing log-loss. Reported for all held-out plays and for players under --low trophies.

use std::path::PathBuf;
use std::sync::Arc;

use crsim_bot::belief::Info;
use crsim_bot::heuristic::{Heuristic, Knobs};
use crsim_bot::oppmodel::{held_out, record};
use crsim_bot::oppmodel::scenario::ScenarioIndex;
use crsim_bot::oppmodel::tables::{CountTables, Weighting};
use crsim_bot::policy::Policy;
use crsim_tables::battle::data::game_tables::GameTables;
use serde_json::Value;

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

const PLACE_DRAWS: usize = 16;
/// Combined card score: the tables' probability × (scenario vote share + this), so no vote doesn't zero a card.
const COMBINE_FLOOR: f64 = 0.25;

#[derive(Default)]
struct Scores {
    plays: u64,
    top1: [f64; 3],
    loss: [f64; 2],
    waits: u64,
    /// Mean draw distance: [free plays, plays with a threat on our half, plays the heuristic also chose].
    place_tables: [Vec<f64>; 3],
    place_heuristic: Vec<f64>,
    /// Scenario matching card top-1: [alone, combined with the tables].
    knn: [f64; 2],
    place_knn: Vec<f64>,
    timing: [f64; 3],
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (mut dir, mut plays, mut weight, mut low, mut k) = (None, None, "all".to_owned(), 2000i64, 32usize);
    let mut train_frac = 1.0f64;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--tables" => dir = it.next().cloned(),
            "--plays" => plays = it.next().cloned(),
            "--weight" => weight = it.next().cloned().unwrap_or(weight),
            "--low" => low = it.next().and_then(|s| s.parse().ok()).unwrap_or(low),
            "--k" => k = it.next().and_then(|s| s.parse().ok()).unwrap_or(k),
            "--train-frac" => train_frac = it.next().and_then(|s| s.parse().ok()).unwrap_or(train_frac),
            other => panic!("unknown argument {other}"),
        }
    }
    let (Some(dir), Some(plays)) = (dir, plays) else {
        eprintln!("usage: crsim-oppmodel --tables DIR --plays plays.jsonl [--weight all|TARGET/BAND] [--low N]");
        std::process::exit(2);
    };
    let weighting = Weighting::parse(&weight).unwrap_or_else(|e| panic!("{e}"));
    let text = std::fs::read_to_string(&plays).unwrap_or_else(|e| panic!("{plays}: {e}"));
    let lines: Vec<Value> = text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    let (test, mut train): (Vec<&Value>, Vec<&Value>) = lines.iter().partition(|l| held_out(l["file"].as_str().unwrap_or("")));
    train.truncate((train.len() as f64 * train_frac).round() as usize);
    let model = CountTables::build(train.iter().copied(), &weighting);
    let index = ScenarioIndex::build(train.iter().copied());
    let base_rate = train_rate(&train);
    let tables = Arc::new(GameTables::load(&PathBuf::from(dir)).unwrap_or_else(|e| panic!("tables: {e:?}")));
    let mut groups = [Scores::default(), Scores::default()];
    for line in &test {
        let trophies = |side: i32| line["trophies"][side as usize].as_i64().unwrap_or(0);
        score_timing(&model, base_rate, line, low, &mut groups);
        let Ok(doc) = std::fs::read(line["file"].as_str().unwrap_or("")).map_err(drop).and_then(|b| serde_json::from_slice::<Value>(&b).map_err(drop)) else {
            continue;
        };
        let _ = record::extract_with(&tables, &doc, |game, p| {
            let low_player = trophies(p.side) < low;
            for (g, s) in groups.iter_mut().enumerate() {
                if g == 0 || low_player {
                    score_play(&model, &index, k, game, p, s);
                }
            }
        });
    }
    println!("weight {weight}: train {} replays ({} cards), test {}", train.len(), model.cards(), test.len());
    for (name, s) in ["all", &format!("under {low}")].iter().zip(&groups) {
        report(name, s);
    }
}

fn train_rate(train: &[&Value]) -> f64 {
    let (mut thinks, mut plays) = (0.0, 0.0);
    for l in train {
        for c in l["timing"].as_array().into_iter().flatten().flat_map(|s| s.as_array().into_iter().flatten()) {
            thinks += c[1].as_f64().unwrap_or(0.0);
            plays += c[2].as_f64().unwrap_or(0.0);
        }
    }
    plays / thinks.max(1.0)
}

/// Timing log-loss per think tick: [tables, constant rate, think ticks].
fn score_timing(model: &CountTables, base: f64, line: &Value, low: i64, groups: &mut [Scores; 2]) {
    for side in 0..2 {
        let low_player = line["trophies"][side].as_i64().unwrap_or(0) < low;
        for c in line["timing"][side].as_array().into_iter().flatten() {
            let (k, n, p) = (c[0].as_u64().unwrap_or(0) as u16, c[1].as_f64().unwrap_or(0.0), c[2].as_f64().unwrap_or(0.0));
            let ll = |q: f64| -(p * q.ln() + (n - p) * (1.0 - q).ln());
            for (g, s) in groups.iter_mut().enumerate() {
                if g == 0 || low_player {
                    s.timing[0] += ll(model.play_prob(k));
                    s.timing[1] += ll(base);
                    s.timing[2] += n;
                }
            }
        }
    }
}

fn score_play(
    model: &CountTables,
    index: &ScenarioIndex,
    k: usize,
    game: &crsim_bot::game::Game,
    p: &record::PlayRecord,
    s: &mut Scores,
) {
    if p.hand.len() < 2 {
        return;
    }
    s.plays += 1;
    let key = p.situation.key;
    let unit = p.situation.threat_unit.as_deref();
    let scores: Vec<f64> = p.hand.iter().map(|c| model.card_score(c, key, unit)).collect();
    let total: f64 = scores.iter().sum();
    let actual = p.hand.iter().position(|c| *c == p.card).unwrap_or(0);
    let argmax = |v: &[f64]| (0..v.len()).max_by(|&a, &b| v[a].total_cmp(&v[b])).unwrap_or(0);
    let best = argmax(&scores);
    s.top1[0] += f64::from(u8::from(best == actual));
    let votes = index.card_votes(&p.situation, &p.hand, k);
    let vote_total: f64 = votes.iter().sum::<f64>().max(1e-9);
    s.knn[0] += f64::from(u8::from(argmax(&votes) == actual));
    let both: Vec<f64> = scores.iter().zip(&votes).map(|(t, v)| t / total * (v / vote_total + COMBINE_FLOOR)).collect();
    s.knn[1] += f64::from(u8::from(argmax(&both) == actual));
    if let Some((x, y)) = index.place(&p.situation, &p.card, k) {
        s.place_knn.push(tiles(x - p.x, y - p.y));
    }
    s.top1[1] += 1.0 / p.hand.len() as f64;
    s.loss[0] -= (scores[actual] / total).ln();
    s.loss[1] += (p.hand.len() as f64).ln();
    let draws: Vec<(i32, i32)> = (0..PLACE_DRAWS)
        .filter_map(|i| model.place(&p.card, key, p.situation.threat, (i as f64 + 0.5) / PLACE_DRAWS as f64))
        .collect();
    let spread = |a: &(i32, i32)| draws.iter().map(|b| tiles(a.0 - b.0, a.1 - b.1)).sum::<f64>();
    let ours = draws
        .iter()
        .min_by(|a, b| spread(a).total_cmp(&spread(b)))
        .map_or(f64::NAN, |m| tiles(m.0 - p.x, m.1 - p.y));
    s.place_tables[usize::from(p.situation.threat.is_some())].push(ours);
    match Heuristic::new(Knobs::all(), Info::Perfect).act(game, p.side) {
        None => s.waits += 1,
        Some(d) => {
            let name = &game.card(p.side, game.hand(p.side)[d.slot as usize]).name;
            if *name == p.card {
                s.top1[2] += 1.0;
                s.place_heuristic.push(tiles(p.situation.canon_x(d.x) - p.x, game.mirror_y(p.side, d.y) - p.y));
                s.place_tables[2].push(ours);
            }
        }
    }
}

fn tiles(dx: i32, dy: i32) -> f64 {
    ((dx as f64).powi(2) + (dy as f64).powi(2)).sqrt() / 1000.0
}

fn median(v: &[f64]) -> f64 {
    let mut v = v.to_vec();
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(f64::NAN)
}

fn report(name: &str, s: &Scores) {
    let n = s.plays.max(1) as f64;
    println!(
        "{name:>12}: {} plays | card top-1 tables {:.1}% uniform {:.1}% heuristic {:.1}% (waits {:.0}%) | \
         card loss tables {:.3} uniform {:.3} | place tiles tables free {:.2} near threat {:.2} | \
         same-card plays: tables {:.2} heuristic {:.2} | timing loss tables {:.4} constant {:.4} | \
         scenario matching: card top-1 {:.1}% with tables {:.1}% place tiles {:.2}",
        s.plays,
        100.0 * s.top1[0] / n,
        100.0 * s.top1[1] / n,
        100.0 * s.top1[2] / n,
        100.0 * s.waits as f64 / n,
        s.loss[0] / n,
        s.loss[1] / n,
        median(&s.place_tables[0]),
        median(&s.place_tables[1]),
        median(&s.place_tables[2]),
        median(&s.place_heuristic),
        s.timing[0] / s.timing[2].max(1.0),
        s.timing[1] / s.timing[2].max(1.0),
        100.0 * s.knn[0] / n,
        100.0 * s.knn[1] / n,
        median(&s.place_knn),
    );
}
