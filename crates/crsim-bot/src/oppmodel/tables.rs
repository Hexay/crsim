//! Count tables over play records (record.rs), each replay side weighted by its player's trophies:
//! P(play | key) per think tick, a card's choice rate among the hand at a play, and its placements, side-local,
//! as offsets from the threat when one is on our half and absolute otherwise. Sparse cells back off to the
//! card's overall rate and then the global one, `PRIOR` weighted plays deep.

use std::collections::HashMap;

use serde_json::Value;

use super::situation::KEYS;

const PRIOR: f64 = 4.0;

/// How a replay side's trophies weight its plays: equal, or exp(-|trophies - target| / band).
#[derive(Clone, Copy, Debug)]
pub struct Weighting {
    pub target: i64,
    pub band: Option<i64>,
}

impl Weighting {
    /// "all", or "TARGET/BAND".
    pub fn parse(spec: &str) -> Result<Self, String> {
        if spec == "all" {
            return Ok(Weighting { target: 0, band: None });
        }
        let (t, b) = spec.split_once('/').ok_or(format!("weighting {spec}: want all or TARGET/BAND"))?;
        let num = |s: &str| s.parse::<i64>().map_err(|e| format!("weighting {spec}: {e}"));
        Ok(Weighting { target: num(t)?, band: Some(num(b)?.max(1)) })
    }

    pub fn weight(&self, trophies: i64) -> f64 {
        self.band.map_or(1.0, |b| (-((trophies - self.target).abs() as f64) / b as f64).exp())
    }
}

#[derive(Default)]
struct Places {
    /// (cumulative weight, x, y): offsets from the threat, or absolute when there was none.
    near_threat: Vec<(f64, i32, i32)>,
    free: Vec<(f64, i32, i32)>,
}

impl Places {
    fn add(&mut self, w: f64, x: i32, y: i32, threat: Option<(i32, i32)>) {
        match threat {
            Some((tx, ty)) => push(&mut self.near_threat, w, x - tx, y - ty),
            None => push(&mut self.free, w, x, y),
        }
    }

    fn weight(&self) -> f64 {
        self.near_threat.last().map_or(0.0, |s| s.0) + self.free.last().map_or(0.0, |s| s.0)
    }

    fn draw(&self, threat: Option<(i32, i32)>, r: f64) -> Option<(i32, i32)> {
        if let Some((tx, ty)) = threat
            && let Some((dx, dy)) = pick(&self.near_threat, r)
        {
            return Some((tx + dx, ty + dy));
        }
        pick(&self.free, r).or_else(|| pick(&self.near_threat, r).zip(threat).map(|(d, t)| (t.0 + d.0, t.1 + d.1)))
    }
}

/// A card's placements in every situation, and per situation key.
#[derive(Default)]
struct CardPlaces {
    pooled: Places,
    by_key: HashMap<u16, Places>,
}

/// Weighted plays a (card, key) cell needs before its own placements replace the card's pooled ones.
const MIN_KEY_PLACES: f64 = 8.0;

fn push(v: &mut Vec<(f64, i32, i32)>, w: f64, x: i32, y: i32) {
    let total = v.last().map_or(0.0, |s| s.0);
    v.push((total + w, x, y));
}

fn pick(v: &[(f64, i32, i32)], r: f64) -> Option<(i32, i32)> {
    let total = v.last()?.0;
    let i = v.partition_point(|s| s.0 <= r * total).min(v.len() - 1);
    Some((v[i].1, v[i].2))
}

#[derive(Default)]
pub struct CountTables {
    /// Per key: [weighted think ticks, weighted ticks with a play].
    timing: Vec<[f64; 2]>,
    /// Per card and key: [weighted plays it was in hand at, weighted plays it was chosen].
    choice: HashMap<String, Vec<[f64; 2]>>,
    card_total: HashMap<String, [f64; 2]>,
    /// Per (card, attacking unit on our half): [in hand, chosen], for `card_score`'s answer lift.
    answers: HashMap<(String, String), [f64; 2]>,
    places: HashMap<String, CardPlaces>,
    totals: [f64; 4],
}

impl CountTables {
    /// From plays.jsonl lines (record::ReplayRecord::to_json).
    pub fn build<'a>(lines: impl IntoIterator<Item = &'a Value>, w: &Weighting) -> Self {
        let mut t = CountTables { timing: vec![[0.0; 2]; KEYS], ..Default::default() };
        for r in lines {
            let weight = |side: usize| w.weight(r["trophies"][side].as_i64().unwrap_or(0));
            for side in 0..2 {
                for c in r["timing"][side].as_array().into_iter().flatten() {
                    let (k, thinks, plays) = (at(c, 0) as usize, at(c, 1) as f64, at(c, 2) as f64);
                    t.timing[k][0] += weight(side) * thinks;
                    t.timing[k][1] += weight(side) * plays;
                }
            }
            for p in r["plays"].as_array().into_iter().flatten() {
                t.add_play(p, weight(p["side"].as_i64().unwrap_or(0) as usize));
            }
        }
        let [thinks, plays] = col_sum(t.timing.iter());
        let [in_hand, chosen] = col_sum(t.card_total.values());
        t.totals = [thinks, plays, in_hand, chosen];
        t
    }

    fn add_play(&mut self, p: &Value, w: f64) {
        let key = p["key"].as_u64().unwrap_or(0) as usize;
        let card = p["card"].as_str().unwrap_or("").to_owned();
        let unit = p["threat_unit"].as_str();
        for c in p["hand"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            self.choice.entry(c.to_owned()).or_insert_with(|| vec![[0.0; 2]; KEYS])[key][0] += w;
            self.card_total.entry(c.to_owned()).or_default()[0] += w;
            if let Some(u) = unit {
                self.answers.entry((c.to_owned(), u.to_owned())).or_default()[0] += w;
            }
        }
        self.choice.entry(card.clone()).or_insert_with(|| vec![[0.0; 2]; KEYS])[key][1] += w;
        self.card_total.entry(card.clone()).or_default()[1] += w;
        if let Some(u) = unit {
            self.answers.entry((card.clone(), u.to_owned())).or_default()[1] += w;
        }
        let (x, y) = (p["x"].as_i64().unwrap_or(0) as i32, p["y"].as_i64().unwrap_or(0) as i32);
        let t = &p["threat"];
        let threat = t.is_array().then(|| (at(t, 0) as i32, at(t, 1) as i32));
        let places = self.places.entry(card).or_default();
        places.pooled.add(w, x, y, threat);
        places.by_key.entry(key as u16).or_default().add(w, x, y, threat);
    }

    /// Chance a think tick in `key` gives a play.
    pub fn play_prob(&self, key: u16) -> f64 {
        let global = self.totals[1] / self.totals[0].max(1e-9);
        let [thinks, plays] = self.timing.get(key as usize).copied().unwrap_or_default();
        (plays + PRIOR * 20.0 * global) / (thinks + PRIOR * 20.0)
    }

    /// Relative chance `card` is the one played from a hand holding it, in `key`, times its lift against the
    /// attacking unit on our half (how much likelier it is chosen against that unit than overall).
    pub fn card_score(&self, card: &str, key: u16, threat_unit: Option<&str>) -> f64 {
        let global = self.totals[3] / self.totals[2].max(1e-9);
        let [in_hand, chosen] = self.card_total.get(card).copied().unwrap_or_default();
        let rate = (chosen + PRIOR * global) / (in_hand + PRIOR);
        let [kh, kc] = self.choice.get(card).and_then(|v| v.get(key as usize)).copied().unwrap_or_default();
        let by_key = (kc + PRIOR * rate) / (kh + PRIOR);
        let lift = threat_unit.map_or(1.0, |u| {
            let [ah, ac] = self.answers.get(&(card.to_owned(), u.to_owned())).copied().unwrap_or_default();
            (ac + PRIOR * rate) / (ah + PRIOR) / rate
        });
        by_key * lift
    }

    /// A side-local, canonical placement for `card` in `key` drawn with `r` in [0, 1): around `threat` (same
    /// frame) when there is one and the card has such plays, else from its free plays. Uses the (card, key)
    /// cell once it has MIN_KEY_PLACES, else all the card's plays. None for a card never seen played.
    pub fn place(&self, card: &str, key: u16, threat: Option<(i32, i32)>, r: f64) -> Option<(i32, i32)> {
        let places = self.places.get(card)?;
        let cell = places.by_key.get(&key).filter(|p| p.weight() >= MIN_KEY_PLACES).unwrap_or(&places.pooled);
        cell.draw(threat, r)
    }

    /// Built from every line of a plays.jsonl (crsim-plays).
    pub fn load(path: &str, w: &Weighting) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
        let lines: Vec<Value> = text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
        Ok(Self::build(&lines, w))
    }

    pub fn cards(&self) -> usize {
        self.card_total.len()
    }
}

fn col_sum<'a>(rows: impl Iterator<Item = &'a [f64; 2]>) -> [f64; 2] {
    rows.fold([0.0; 2], |a, c| [a[0] + c[0], a[1] + c[1]])
}

fn at(v: &Value, i: usize) -> i64 {
    v[i].as_i64().unwrap_or(0)
}
