//! The pinned net vocabulary (data/net_vocab.json) against the tables it was built from: version 1 is their
//! sorted union, and maps each set by name. Needs ~/.crsim/tables/{16.635.8,17.456.261206}; skipped without.

use std::path::PathBuf;
use std::sync::Arc;

use crsim_env::net_vocab::NetVocab;
use crsim_env::vocab::Vocabulary;
use crsim_tables::battle::data::game_tables::GameTables;

const SOURCES: [&str; 2] = ["16.635.8", "17.456.261206"];

fn vocabularies() -> Option<Vec<Vocabulary>> {
    let root = PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".crsim/tables");
    let mut out = Vec::new();
    for version in SOURCES {
        let dir = root.join(version);
        if !dir.is_dir() {
            eprintln!("skipped: no game tables at {}", dir.display());
            return None;
        }
        out.push(Vocabulary::new(&Arc::new(GameTables::load(&dir).expect("tables load"))).expect("a vocabulary"));
    }
    Some(out)
}

#[test]
fn pinned_v1_is_the_sorted_union_of_its_sources() {
    let Some(vocabs) = vocabularies() else { return };
    let pinned = NetVocab::pinned();
    assert_eq!(pinned.version(), 1, "a later version appends: replace this test with an append check");
    let built = NetVocab::build(None, &vocabs.iter().collect::<Vec<_>>()).expect("a union");
    assert_eq!(pinned.to_json(), built.to_json());
    assert!(pinned.names().windows(2).all(|w| w[0] < w[1]));
}

#[test]
fn ids_map_by_name() {
    let Some(vocabs) = vocabularies() else { return };
    let net = NetVocab::pinned();
    for v in &vocabs {
        let map = net.map(v).expect("every name is in the net vocabulary");
        for (id, name) in v.names().iter().enumerate() {
            assert_eq!(net.names()[map.name(id as i32) as usize], *name);
        }
        for (id, name) in v.buff_names().iter().enumerate() {
            assert_eq!(net.buff_names()[map.buff(id as i32) as usize], *name);
        }
        assert_eq!((map.name(-1), map.buff(-1)), (-1, -1));
    }
}

#[test]
fn an_extension_keeps_every_id() {
    let Some(vocabs) = vocabularies() else { return };
    let first = NetVocab::build(None, &[&vocabs[0]]).expect("v1 of one set");
    let next = NetVocab::build(Some(&first), &[&vocabs[1]]).expect("v2");
    assert_eq!(next.version(), 2);
    assert_eq!(&next.names()[..first.names().len()], first.names());
    assert_eq!(&next.buff_names()[..first.buff_names().len()], first.buff_names());
    let again = NetVocab::from_json(&next.to_json()).expect("its own file reads back");
    assert_eq!(again.hash(), next.hash());
}
