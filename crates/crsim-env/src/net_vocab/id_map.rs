//! A table vocabulary's row and buff ids rewritten as net-vocabulary ids, field by field of a seat's
//! observation. The id fields are the learner's (its header id fields, entity `row`, `buff_*`).

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use crate::schema::*;

#[derive(Clone, Debug)]
pub struct IdMap {
    names: Vec<i32>,
    buffs: Vec<i32>,
    /// Lenient maps only: the message for a table id the net vocabulary lacks (its slot holds `ABSENT`).
    absent: HashMap<(bool, i32), String>,
    /// `as_unknown` maps only: the absent ids already noted on stderr.
    noted: Option<Noted>,
}

/// (is_buff, table id) pairs already reported, shared across clones of one map.
type Noted = Arc<Mutex<HashSet<(bool, i32)>>>;

/// A table id with no net id: refused by `try_seats`, or read as `UNKNOWN` after `as_unknown`.
const ABSENT: i32 = i32::MIN;

/// Header id fields: (first index, count, stride).
const HEADER_IDS: [(usize, usize, usize); 9] = [
    (H_HAND_CARD, len::HAND_SLOTS, 1),
    (H_NEXT_CARD, 1, 1),
    (H_DECK, len::DECK_SIZE, 1),
    (H_ENEMY_SEEN, len::DECK_SIZE, 1),
    (H_QUEUE, len::QUEUE_SLOTS, 1),
    (H_PENDING, len::PENDING_ROWS, len::PENDING_INTS),
    (H_ABILITY, len::ABILITY_SLOTS, len::ABILITY_INTS),
    (H_ENEMY_PLAYS, len::ENEMY_PLAY_ROWS, len::ENEMY_PLAY_INTS),
    (H_ENEMY_PLAYS + 1, len::ENEMY_PLAY_ROWS, len::ENEMY_PLAY_INTS),
];

impl IdMap {
    pub(super) fn new(names: Vec<i32>, buffs: Vec<i32>) -> Self {
        IdMap { names, buffs, absent: HashMap::new(), noted: None }
    }

    /// This lenient map, reading an id the net vocabulary lacks as `UNKNOWN` (the net's padding embedding)
    /// instead of refusing, with one stderr note per id the first time an observation meets it. For live
    /// inference, which cannot skip an observation; labelling keeps refusing (`try_seats`).
    pub fn as_unknown(mut self) -> Self {
        self.noted = Some(Arc::new(Mutex::new(HashSet::new())));
        self
    }

    /// The messages of the table ids the net vocabulary lacks, sorted.
    pub fn absent_messages(&self) -> Vec<String> {
        let mut all: Vec<String> = self.absent.values().cloned().collect();
        all.sort();
        all
    }

    /// `names`/`buffs` as `Option`s: a `None` table id refuses, with `absent`'s message, when an
    /// observation meets it (`try_seats`).
    pub(super) fn lenient(names: Vec<Option<i32>>, buffs: Vec<Option<i32>>, absent: impl Fn(bool, usize) -> String) -> Self {
        let mut messages = HashMap::new();
        let mut fill = |list: Vec<Option<i32>>, buff: bool| -> Vec<i32> {
            list.into_iter()
                .enumerate()
                .map(|(id, net)| net.unwrap_or_else(|| {
                    messages.insert((buff, id as i32), absent(buff, id));
                    ABSENT
                }))
                .collect()
        };
        let (names, buffs) = (fill(names, false), fill(buffs, true));
        IdMap { names, buffs, absent: messages, noted: None }
    }

    /// `seats`, or the message of the first id the net vocabulary lacks (then `obs` is left unchanged).
    pub fn try_seats(&self, obs: &mut [i32]) -> Result<(), String> {
        for o in obs.as_chunks_mut::<SEAT_INTS>().0.iter_mut() {
            let mut met = None;
            Self::visit(o, |buff, v| {
                if met.is_none() && *v >= 0 {
                    met = self.absent.get(&(buff, *v)).cloned();
                }
            });
            if let Some(message) = met {
                return Err(message);
            }
        }
        self.seats(obs);
        Ok(())
    }

    /// Calls `f(is_buff, field)` on every id field of one seat's observation.
    fn visit(o: &mut [i32], mut f: impl FnMut(bool, &mut i32)) {
        assert_eq!(o.len(), SEAT_INTS, "one seat's observation");
        for at in Self::header_indices() {
            f(false, &mut o[at]);
        }
        let count = o[H_ENTITY_COUNT].clamp(0, MAX_ENTITIES as i32) as usize;
        for row in o[HEADER_INTS..].as_chunks_mut::<ENTITY_INTS>().0.iter_mut().take(count) {
            f(false, &mut row[E_ROW]);
            for b in 0..BUFF_SLOTS {
                f(true, &mut row[E_BUFFS + 2 * b]);
            }
        }
    }

    /// A row id's net id; negatives (unknown, none) are kept.
    pub fn name(&self, id: i32) -> i32 {
        self.known(false, id, remap(&self.names, id, "row"))
    }

    pub fn buff(&self, id: i32) -> i32 {
        self.known(true, id, remap(&self.buffs, id, "buff"))
    }

    /// `net`, or `UNKNOWN` for an absent id of an `as_unknown` map (noted once).
    fn known(&self, buff: bool, id: i32, net: i32) -> i32 {
        match (&self.noted, net) {
            (Some(noted), ABSENT) => {
                if noted.lock().expect("noted set").insert((buff, id)) {
                    eprintln!("net: {}; read as unknown", self.absent[&(buff, id)]);
                }
                UNKNOWN
            }
            _ => net,
        }
    }

    /// The header indices that hold row ids.
    pub fn header_indices() -> impl Iterator<Item = usize> {
        HEADER_IDS.iter().flat_map(|&(at, n, stride)| (0..n).map(move |k| at + k * stride))
    }

    /// Rewrites one seat's observation (`SEAT_INTS`) in place. Entity rows past the count are padding and
    /// are left as written.
    pub fn seat(&self, o: &mut [i32]) {
        Self::visit(o, |buff, v| *v = if buff { self.buff(*v) } else { self.name(*v) });
    }

    /// Rewrites consecutive seat observations.
    pub fn seats(&self, obs: &mut [i32]) {
        obs.as_chunks_mut::<SEAT_INTS>().0.iter_mut().for_each(|o| self.seat(o));
    }
}

fn remap(map: &[i32], id: i32, what: &str) -> i32 {
    if id < 0 {
        return id;
    }
    *map.get(id as usize).unwrap_or_else(|| panic!("{what} id {id} is past the table vocabulary ({})", map.len()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::names::{entity_fields, header_fields};

    /// The learner's header id fields: the map must rewrite exactly these.
    const CRRL_ID_FIELDS: [&str; 9] = ["hand_card", "next_card", "deck", "enemy_seen", "pending_card",
                                       "ability_champion", "enemy_play_card", "enemy_play_cast", "queue"];

    #[test]
    fn header_ids_are_crrls_id_fields() {
        let named: Vec<usize> = header_fields()
            .iter()
            .enumerate()
            .filter(|(_, f)| CRRL_ID_FIELDS.contains(&f.as_str()))
            .map(|(i, _)| i)
            .collect();
        let mut ours: Vec<usize> = IdMap::header_indices().collect();
        ours.sort();
        assert_eq!(ours, named);
        let entity = entity_fields();
        assert_eq!(entity[E_ROW], "row");
        assert!((0..BUFF_SLOTS).all(|b| entity[E_BUFFS + 2 * b] == format!("buff_{b}")));
    }

    #[test]
    fn seat_rewrites_ids_and_nothing_else() {
        let map = IdMap::new((0..10).map(|i| 100 + i).collect(), (0..10).map(|i| 50 + i).collect());
        let mut o: Vec<i32> = (0..SEAT_INTS as i32).map(|i| i % 7 - 1).collect();
        o[H_ENTITY_COUNT] = 2;
        let before = o.clone();
        map.seat(&mut o);
        let ids: Vec<usize> = IdMap::header_indices().collect();
        let row_at = |r: usize, f: usize| HEADER_INTS + r * ENTITY_INTS + f;
        for (i, (&a, &b)) in before.iter().zip(&o).enumerate() {
            let entity = (i >= HEADER_INTS).then(|| ((i - HEADER_INTS) / ENTITY_INTS, (i - HEADER_INTS) % ENTITY_INTS));
            let buff = entity.is_some_and(|(r, f)| r < 2 && (0..BUFF_SLOTS).any(|k| f == E_BUFFS + 2 * k));
            let row = entity.is_some_and(|(r, f)| r < 2 && f == E_ROW);
            let want = match () {
                _ if a < 0 => a,
                _ if ids.contains(&i) || row => 100 + a,
                _ if buff => 50 + a,
                _ => a,
            };
            assert_eq!(b, want, "index {i}");
        }
        assert_eq!(o[row_at(2, E_ROW)], before[row_at(2, E_ROW)], "padding rows are left");
    }

    #[test]
    fn lenient_map_refuses_only_an_observation_meeting_the_missing_name() {
        let names = (0..10).map(|i| (i != 7).then_some(100 + i)).collect();
        let map = IdMap::lenient(names, (0..10).map(|i| Some(50 + i)).collect(), |buff, id| format!("{buff} {id}"));
        let mut clean = vec![-1; SEAT_INTS];
        clean[H_ENTITY_COUNT] = 1;
        clean[HEADER_INTS + E_ROW] = 3;
        let mut meets = clean.clone();
        meets[HEADER_INTS + E_ROW] = 7;
        assert_eq!(map.try_seats(&mut clean), Ok(()));
        assert_eq!(clean[HEADER_INTS + E_ROW], 103);
        assert_eq!(map.try_seats(&mut meets), Err("false 7".to_owned()));
        assert_eq!(meets[HEADER_INTS + E_ROW], 7, "a refused observation is left unchanged");
    }

    #[test]
    fn unknown_map_reads_a_missing_name_as_unknown() {
        let names = (0..10).map(|i| (i != 7).then_some(100 + i)).collect();
        let buffs = (0..10).map(|i| (i != 2).then_some(50 + i)).collect();
        let map = IdMap::lenient(names, buffs, |buff, id| format!("{buff} {id}")).as_unknown();
        assert_eq!(map.absent_messages(), vec!["false 7".to_owned(), "true 2".to_owned()]);
        let mut o = vec![-1; SEAT_INTS];
        o[H_ENTITY_COUNT] = 2;
        o[HEADER_INTS + E_ROW] = 7;
        o[HEADER_INTS + E_BUFFS] = 2;
        o[HEADER_INTS + ENTITY_INTS + E_ROW] = 3;
        o[H_HAND_CARD] = 7;
        map.seats(&mut o);
        assert_eq!(o[HEADER_INTS + E_ROW], UNKNOWN);
        assert_eq!(o[HEADER_INTS + E_BUFFS], UNKNOWN);
        assert_eq!(o[H_HAND_CARD], UNKNOWN);
        assert_eq!(o[HEADER_INTS + ENTITY_INTS + E_ROW], 103, "known ids still map");
        assert_eq!(map.noted.as_ref().unwrap().lock().unwrap().len(), 2, "each absent id noted once");
    }
}
