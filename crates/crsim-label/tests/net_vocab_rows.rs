//! 16.635 label rows in the net vocabulary equal today's rows modulo the id map: every id field names the same
//! row or buff, every other int is unchanged. The id fields are read off the schema's field names (the
//! learner's id fields), not off the map. Inputs: see tests/common; skipped without them.

mod common;

use std::path::PathBuf;

use crsim_env::config::EnvConfig;
use crsim_env::ladder::Shared;
use crsim_env::net_vocab::NetVocab;
use crsim_env::schema::names::{entity_fields, header_fields};
use crsim_env::schema::{ENTITY_INTS, H_ENTITY_COUNT, HEADER_INTS, SEAT_INTS};
use serde_json::Value;

const CASES: [&str; 2] = ["16.635.8/battles/20261128-041545", "16.635.8-server/battles"];
const ID_FIELDS: [&str; 9] = ["hand_card", "next_card", "deck", "enemy_seen", "pending_card", "ability_champion",
                              "enemy_play_card", "enemy_play_cast", "queue"];

enum Kind {
    Plain,
    Row,
    Buff,
}

fn kinds() -> Vec<Kind> {
    let mut out: Vec<Kind> = header_fields()
        .iter()
        .map(|f| if ID_FIELDS.contains(&f.as_str()) { Kind::Row } else { Kind::Plain })
        .collect();
    for f in entity_fields() {
        out.push(match f.as_str() {
            "row" => Kind::Row,
            "buff_0" | "buff_1" | "buff_2" => Kind::Buff,
            _ => Kind::Plain,
        });
    }
    out
}

fn docs() -> Option<Vec<Value>> {
    let mut docs = vec![common::reference(&format!("{}/scenario.json", CASES[0]))?];
    let mut server: Vec<PathBuf> = std::fs::read_dir(common::references().join(CASES[1])).map_or_else(|_| Vec::new(), |d| {
        d.filter_map(|e| e.ok()).map(|e| e.path().join("scenario.json")).filter(|p| p.is_file()).collect()
    });
    server.sort();
    docs.extend(server.iter().take(2).map(|p| serde_json::from_slice(&std::fs::read(p).expect("a reference")).expect("JSON")));
    Some(docs)
}

#[test]
fn remapped_rows_equal_todays_modulo_the_id_map() {
    let Some(tables) = common::tables() else { return };
    let Some(docs) = docs() else { return };
    let shared = Shared::new(tables, EnvConfig::default()).expect("config");
    let (table, net) = (&shared.vocabulary, NetVocab::pinned());
    let map = net.map(table).expect("16.635.8 maps");
    let kinds = kinds();
    assert_eq!(kinds.len(), HEADER_INTS + ENTITY_INTS);
    let mut checked = [0usize; 3];
    for doc in docs {
        let today = crsim_label::labeller::label(&shared, &doc);
        let mut remapped = today.clone();
        remapped.remap(&map);
        assert_eq!((remapped.actions.clone(), remapped.masks.clone()), (today.actions.clone(), today.masks.clone()));
        let (old_obs, new_obs) = (today.dense_observations(), remapped.dense_observations());
        let new_rows = new_obs.as_chunks::<SEAT_INTS>().0;
        for (old, new) in old_obs.as_chunks::<SEAT_INTS>().0.iter().zip(new_rows) {
            let count = old[H_ENTITY_COUNT] as usize;
            for (i, (&a, &b)) in old.iter().zip(new).enumerate() {
                let field = if i < HEADER_INTS { i } else { HEADER_INTS + (i - HEADER_INTS) % ENTITY_INTS };
                let padding = i >= HEADER_INTS && (i - HEADER_INTS) / ENTITY_INTS >= count;
                match (&kinds[field], padding || a < 0) {
                    (Kind::Plain, _) | (_, true) => {
                        assert_eq!(a, b, "int {i}");
                        checked[0] += 1;
                    }
                    (Kind::Row, false) => {
                        assert_eq!(net.names()[b as usize], table.names()[a as usize], "row id at {i}");
                        checked[1] += 1;
                    }
                    (Kind::Buff, false) => {
                        assert_eq!(net.buff_names()[b as usize], table.buff_names()[a as usize], "buff id at {i}");
                        checked[2] += 1;
                    }
                }
            }
        }
    }
    assert!(checked[1] > 1000 && checked[2] > 0, "ids checked: {checked:?}");
}
