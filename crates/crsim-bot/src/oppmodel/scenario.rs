//! Scenario matching: the recorded plays whose situation vector is nearest the current one (each dimension
//! scaled by its spread over the index), restricted to plays of cards the player now holds. They vote on the
//! card (weight 1 / (distance + VOTE_SOFTEN)) and give the placement as the medoid of their own placements of it.
//! Brute force: ~70k rows × DIMS per query, about a millisecond, so it runs once per decision, not in rollouts.

use std::collections::HashMap;

use serde_json::Value;

use super::situation::{DIMS, Situation};

const VOTE_SOFTEN: f32 = 0.5;

struct Row {
    vec: [f32; DIMS],
    card: u16,
    /// Side-local, canonical placement; offset from the threat when the row had one.
    place: (i32, i32),
    near_threat: bool,
}

pub struct ScenarioIndex {
    rows: Vec<Row>,
    cards: HashMap<String, u16>,
    inv_scale: [f32; DIMS],
}

impl ScenarioIndex {
    /// From plays.jsonl lines (record::ReplayRecord::to_json).
    pub fn build<'a>(lines: impl IntoIterator<Item = &'a Value>) -> Self {
        let mut cards: HashMap<String, u16> = HashMap::new();
        let mut rows = Vec::new();
        for p in lines.into_iter().flat_map(|l| l["plays"].as_array().into_iter().flatten()) {
            let mut vec = [0f32; DIMS];
            for (d, v) in vec.iter_mut().zip(p["vec"].as_array().into_iter().flatten()) {
                *d = v.as_f64().unwrap_or(0.0) as f32;
            }
            let n = cards.len() as u16;
            let card = *cards.entry(p["card"].as_str().unwrap_or("").to_owned()).or_insert(n);
            let (x, y) = (p["x"].as_i64().unwrap_or(0) as i32, p["y"].as_i64().unwrap_or(0) as i32);
            let t = &p["threat"];
            let near_threat = t.is_array();
            let place = if near_threat { (x - t[0].as_i64().unwrap_or(0) as i32, y - t[1].as_i64().unwrap_or(0) as i32) } else { (x, y) };
            rows.push(Row { vec, card, place, near_threat });
        }
        ScenarioIndex { inv_scale: inv_spread(&rows), rows, cards }
    }

    fn dist(&self, a: &[f32; DIMS], b: &[f32; DIMS]) -> f32 {
        (0..DIMS).map(|i| ((a[i] - b[i]) * self.inv_scale[i]).powi(2)).sum::<f32>().sqrt()
    }

    /// The `k` nearest rows to `s` among those `keep` accepts, with distances.
    fn nearest(&self, s: &Situation, k: usize, keep: impl Fn(&Row) -> bool) -> Vec<(f32, &Row)> {
        let mut hits: Vec<(f32, &Row)> = self.rows.iter().filter(|r| keep(r)).map(|r| (self.dist(&s.vec, &r.vec), r)).collect();
        hits.sort_by(|a, b| a.0.total_cmp(&b.0));
        hits.truncate(k);
        hits
    }

    /// A vote per card of `hand` (same order) from the `k` nearest plays of any of them; 0 for an unseen card.
    pub fn card_votes(&self, s: &Situation, hand: &[String], k: usize) -> Vec<f64> {
        let ids: Vec<Option<u16>> = hand.iter().map(|c| self.cards.get(c).copied()).collect();
        let mut votes = vec![0.0; hand.len()];
        for (d, r) in self.nearest(s, k, |r| ids.contains(&Some(r.card))) {
            for (v, id) in votes.iter_mut().zip(&ids) {
                if *id == Some(r.card) {
                    *v += 1.0 / f64::from(d + VOTE_SOFTEN);
                }
            }
        }
        votes
    }

    /// The medoid of the `k` nearest plays of `card`, side-local and canonical; threat-relative rows are put
    /// around `s.threat` and skipped when there is none now.
    pub fn place(&self, s: &Situation, card: &str, k: usize) -> Option<(i32, i32)> {
        let id = *self.cards.get(card)?;
        let spots: Vec<(i32, i32)> = self
            .nearest(s, k, |r| r.card == id && (r.near_threat == s.threat.is_some()))
            .into_iter()
            .filter_map(|(_, r)| match (r.near_threat, s.threat) {
                (true, Some((tx, ty))) => Some((tx + r.place.0, ty + r.place.1)),
                (false, _) => Some(r.place),
                (true, None) => None,
            })
            .collect();
        let spread = |a: &(i32, i32)| spots.iter().map(|b| (a.0 - b.0).abs() as i64 + (a.1 - b.1).abs() as i64).sum::<i64>();
        spots.iter().min_by_key(|a| spread(a)).copied()
    }
}

/// 1 / standard deviation per dimension (1 for a constant one).
fn inv_spread(rows: &[Row]) -> [f32; DIMS] {
    let n = rows.len().max(1) as f64;
    let mut out = [1f32; DIMS];
    for (i, o) in out.iter_mut().enumerate() {
        let mean = rows.iter().map(|r| f64::from(r.vec[i])).sum::<f64>() / n;
        let var = rows.iter().map(|r| (f64::from(r.vec[i]) - mean).powi(2)).sum::<f64>() / n;
        if var > 1e-9 {
            *o = (1.0 / var.sqrt()) as f32;
        }
    }
    out
}
