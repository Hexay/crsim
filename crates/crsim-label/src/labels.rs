//! A replay's label rows and counts.

use crsim_env::net_vocab::IdMap;
use crsim_env::schema::{ENTITY_INTS, H_ENTITY_COUNT, HEADER_INTS, MAX_ENTITIES, SEAT_INTS};
use serde_json::{Map, Value, json};

/// Row flags (ReplayLabeller constants).
pub const LABEL_MASKED: i32 = 1;
pub const COLLISION: i32 = 2;
pub const INEXPRESSIBLE: i32 = 4;
pub const POINT_UNMATCHED: i32 = 8;
pub const GIVEN_AS_RECORDED: i32 = 16;
pub const UNPROMISED: i32 = 32;

/// ReplayLabeller.COUNT_NAMES, in its order.
pub const COUNT_NAMES: [&str; 20] = [
    "decisions",
    "rows",
    "commands",
    "plays",
    "abilities",
    "labelled",
    "label_masked",
    "collisions",
    "inexpressible",
    "not_in_hand",
    "ability_unit_unknown",
    "option_differs",
    "point_unmatched",
    "given_as_recorded",
    "refused_at_giving",
    "point_moved",
    "not_modelled_at_giving",
    "after_end",
    "order_differs",
    "rows_unpromised",
];

/// What became of a replay's commands and rows, by COUNT_NAMES index.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Counts(pub [i32; 20]);

impl Counts {
    pub fn get(&self, name: &str) -> i32 {
        self.0[Self::at(name)]
    }

    pub fn add(&mut self, name: &str, by: i32) {
        self.0[Self::at(name)] += by;
    }

    fn at(name: &str) -> usize {
        COUNT_NAMES.iter().position(|n| *n == name).unwrap_or_else(|| panic!("no count {name}"))
    }
}

/// A seat observation's split: its header, then entity rows up to the header's entity count. The env zero-fills
/// a seat before writing it (crsim_env obs.rs `observe`), so the ints past the counted rows are always zero.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Layout {
    pub header_ints: usize,
    pub entity_ints: usize,
    count_at: Option<usize>,
}

impl Layout {
    /// The env's layout for `SEAT_INTS`; any other width is all header (unit tests' short rows).
    pub fn of(seat_ints: usize) -> Layout {
        if seat_ints == SEAT_INTS {
            Layout { header_ints: HEADER_INTS, entity_ints: ENTITY_INTS, count_at: Some(H_ENTITY_COUNT) }
        } else {
            Layout { header_ints: seat_ints, entity_ints: ENTITY_INTS, count_at: None }
        }
    }

    /// The entity rows a seat observation counts.
    pub fn live(&self, seat: &[i32]) -> usize {
        self.count_at.map_or(0, |at| seat[at].clamp(0, MAX_ENTITIES as i32) as usize)
    }

    /// The ints of a seat observation up to its last counted entity row.
    pub fn used(&self, seat: &[i32]) -> usize {
        self.header_ints + self.live(seat) * self.entity_ints
    }

    /// `dst = src` for seat observations both zero past their counted rows, copying only the counted rows.
    pub fn copy_seat(&self, dst: &mut [i32], src: &[i32]) {
        let n = self.used(dst).max(self.used(src));
        dst[..n].copy_from_slice(&src[..n]);
    }
}

/// One replay's rows, decision after decision, seat 0's row then seat 1's. An observation is kept as its header
/// (`headers`) and its counted entity rows (`entity_counts`, `entities`); the rest of it is zero (`Layout`).
#[derive(Clone, Debug, Default)]
pub struct Labels {
    pub decision_ticks: i32,
    pub seat_ints: usize,
    pub actions_len: usize,
    pub layout: Layout,
    pub headers: Vec<i32>,
    pub entity_counts: Vec<i32>,
    pub entities: Vec<i32>,
    pub masks: Vec<u8>,
    pub actions: Vec<i32>,
    pub ticks: Vec<i32>,
    pub seats: Vec<i32>,
    pub flags: Vec<i32>,
    pub counts: Counts,
    pub stop_tick: i32,
    pub refusal: Option<String>,
    /// The run's `PlayerCommands::mirror_fs_moved`, for the outcome line only: no label file carries it.
    pub mirror_fs: i32,
}

impl Labels {
    pub fn new(decision_ticks: i32, seat_ints: usize, actions_len: usize) -> Self {
        let mut labels = Labels::default();
        labels.reset(decision_ticks, seat_ints, actions_len);
        labels
    }

    /// Empty for another replay, keeping the buffers' capacity.
    pub fn reset(&mut self, decision_ticks: i32, seat_ints: usize, actions_len: usize) {
        for array in [&mut self.headers, &mut self.entity_counts, &mut self.entities] {
            array.clear();
        }
        for array in [&mut self.actions, &mut self.ticks, &mut self.seats, &mut self.flags] {
            array.clear();
        }
        self.masks.clear();
        (self.decision_ticks, self.seat_ints, self.actions_len) = (decision_ticks, seat_ints, actions_len);
        self.layout = Layout::of(seat_ints);
        (self.counts, self.stop_tick, self.refusal, self.mirror_fs) = (Counts::default(), 0, None, 0);
    }

    pub fn rows(&self) -> usize {
        self.actions.len()
    }

    /// Room for both seats' rows of each decision up to `end_tick`, so `add` rarely regrows the buffers.
    pub fn reserve_to(&mut self, end_tick: i32) {
        let rows = 2 * (end_tick.max(0) / self.decision_ticks.max(1) + 1) as usize;
        self.headers.reserve(rows * self.layout.header_ints);
        self.masks.reserve(rows * self.actions_len);
        for array in [&mut self.entity_counts, &mut self.actions, &mut self.ticks, &mut self.seats, &mut self.flags] {
            array.reserve(rows);
        }
    }

    /// Rows.add: one seat's row out of both seats' observation and mask buffers.
    pub fn add(&mut self, observation: &[i32], mask: &[u8], seat: i32, action: i32, tick: i32, flag: i32) {
        let o = &observation[seat as usize * self.seat_ints..(seat as usize + 1) * self.seat_ints];
        let (h, used) = (self.layout.header_ints, self.layout.used(o));
        debug_assert!(o[used..].iter().all(|v| *v == 0), "ints past the counted entity rows are zero");
        self.headers.extend_from_slice(&o[..h]);
        self.entities.extend_from_slice(&o[h..used]);
        self.entity_counts.push(self.layout.live(o) as i32);
        let m = seat as usize * self.actions_len;
        self.masks.extend_from_slice(&mask[m..m + self.actions_len]);
        self.actions.push(action);
        self.ticks.push(tick);
        self.seats.push(seat);
        self.flags.push(flag);
    }

    /// The first `rows` observations in full, as consecutive parts (header, entity rows, zeros) to `f`.
    pub fn dense_parts<E>(&self, rows: usize, mut f: impl FnMut(&[i32]) -> Result<(), E>) -> Result<(), E> {
        let (h, e) = (self.layout.header_ints, self.layout.entity_ints);
        let zeros = vec![0; self.seat_ints - h];
        let mut at = 0;
        for (r, n) in self.entity_counts[..rows].iter().enumerate() {
            let len = *n as usize * e;
            f(&self.headers[r * h..(r + 1) * h])?;
            f(&self.entities[at..at + len])?;
            f(&zeros[len..])?;
            at += len;
        }
        Ok(())
    }

    /// All observations in full (`rows × seat_ints`).
    pub fn dense_observations(&self) -> Vec<i32> {
        let mut out = Vec::with_capacity(self.rows() * self.seat_ints);
        self.dense_parts(self.rows(), |p| {
            out.extend_from_slice(p);
            Ok::<_, ()>(())
        })
        .expect("infallible");
        out
    }

    /// `f` on each observation in full, in order, keeping what it rewrites; stops at its first error.
    fn rewrite_rows(&mut self, mut f: impl FnMut(&mut [i32]) -> Result<(), String>) -> Result<(), String> {
        let (h, e) = (self.layout.header_ints, self.layout.entity_ints);
        let mut o = vec![0; self.seat_ints];
        let mut at = 0;
        for (r, n) in self.entity_counts.iter().enumerate() {
            let len = *n as usize * e;
            o[..h].copy_from_slice(&self.headers[r * h..(r + 1) * h]);
            o[h..h + len].copy_from_slice(&self.entities[at..at + len]);
            f(&mut o)?;
            self.headers[r * h..(r + 1) * h].copy_from_slice(&o[..h]);
            self.entities[at..at + len].copy_from_slice(&o[h..h + len]);
            o[h..h + len].fill(0);
            at += len;
        }
        Ok(())
    }

    /// The observations' row and buff ids rewritten by `map` (into the net vocabulary).
    pub fn remap(&mut self, map: &IdMap) {
        self.rewrite_rows(|o| {
            map.seat(o);
            Ok(())
        })
        .expect("remap has no refusal");
    }

    /// `remap`, or a refusal with no rows when an observation meets an id the net vocabulary lacks.
    pub fn try_remap(&mut self, map: &IdMap) {
        if let Err(reason) = self.rewrite_rows(|o| map.try_seats(o)) {
            self.reset(self.decision_ticks, self.seat_ints, self.actions_len);
            self.refusal = Some(format!("unsupported: {reason}"));
        }
    }

    /// Labels.countsJson: the counts by name, then decision_ticks, stop_tick and refusal.
    pub fn counts_json(&self) -> Value {
        let mut map = Map::new();
        for (name, value) in COUNT_NAMES.iter().zip(self.counts.0) {
            map.insert((*name).to_owned(), json!(value));
        }
        map.insert("decision_ticks".into(), json!(self.decision_ticks));
        map.insert("stop_tick".into(), json!(self.stop_tick));
        map.insert("refusal".into(), json!(self.refusal));
        Value::Object(map)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_and_counts_json_follow_the_pinned_layout() {
        let mut labels = Labels::new(5, 2, 3);
        labels.add(&[1, 2, 3, 4], &[1, 0, 1, 0, 1, 1], 1, 2, 10, COLLISION);
        labels.counts.add("rows", 1);
        assert_eq!((labels.dense_observations(), labels.masks.as_slice()), (vec![3, 4], &[0, 1, 1][..]));
        let json = labels.counts_json();
        let keys: Vec<&String> = json.as_object().unwrap().keys().collect();
        assert_eq!((keys[0].as_str(), keys[19].as_str(), keys[22].as_str()), ("decisions", "rows_unpromised", "refusal"));
        assert_eq!(json["rows"], 1);
    }

    #[test]
    fn rows_keep_the_counted_entities_and_rebuild_the_seat() {
        let mut seats = vec![0; 2 * SEAT_INTS];
        seats[H_ENTITY_COUNT] = 2;
        seats[HEADER_INTS + ENTITY_INTS + 3] = 7;
        seats[SEAT_INTS + 1] = 5;
        let mut labels = Labels::new(5, SEAT_INTS, 1);
        labels.add(&seats, &[1, 1], 0, 0, 0, 0);
        labels.add(&seats, &[1, 1], 1, 0, 0, 0);
        assert_eq!((labels.entity_counts.as_slice(), labels.entities.len()), (&[2, 0][..], 2 * ENTITY_INTS));
        assert_eq!(labels.dense_observations(), seats);
        labels.reset(5, SEAT_INTS, 1);
        assert_eq!((labels.rows(), labels.entities.len(), labels.headers.len()), (0, 0, 0));
    }

    #[test]
    fn copy_seat_clears_the_rows_a_shorter_count_drops() {
        let layout = Layout::of(SEAT_INTS);
        let (mut dst, mut src) = (vec![0; SEAT_INTS], vec![0; SEAT_INTS]);
        src[H_ENTITY_COUNT] = 3;
        src[HEADER_INTS + 2 * ENTITY_INTS] = 9;
        layout.copy_seat(&mut dst, &src);
        assert_eq!(dst, src);
        let mut shorter = vec![0; SEAT_INTS];
        shorter[H_ENTITY_COUNT] = 1;
        shorter[HEADER_INTS] = 4;
        layout.copy_seat(&mut dst, &shorter);
        assert_eq!(dst, shorter);
    }
}
