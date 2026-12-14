//! The metadata a vector hands its learner: the schema, the config's rules and the vocabulary,
//! keys in the schema's order (the Python env package checks it against its own).

use serde_json::{Map, Value, json};

use crate::config::EnvConfig;
use crate::schema::{self, names};
use crate::vocab::Vocabulary;

use super::VecEnv;

pub fn metadata(config: Option<&EnvConfig>, vocabulary: Option<&Vocabulary>) -> Map<String, Value> {
    let mut s = Map::new();
    let ints = [
        ("version", schema::VERSION),
        ("seat_ints", schema::SEAT_INTS as i32),
        ("header_ints", schema::HEADER_INTS as i32),
        ("entity_ints", schema::ENTITY_INTS as i32),
        ("max_entities", schema::MAX_ENTITIES as i32),
        ("actions", schema::ACTIONS),
        ("info_ints", schema::INFO_INTS as i32),
        ("cols", schema::COLS),
        ("rows", schema::ROWS),
        ("tile_units", schema::TILE_UNITS),
        ("hand_slots", schema::HAND_SLOTS),
        ("ability_slots", schema::ABILITY_SLOTS),
        ("first_ability", schema::FIRST_ABILITY),
        ("ability_ints", schema::ABILITY_INTS),
        ("pending_rows", schema::PENDING_ROWS),
        ("enemy_play_rows", schema::ENEMY_PLAY_ROWS),
        ("enemy_play_ints", schema::ENEMY_PLAY_INTS),
        ("queue_slots", schema::QUEUE_SLOTS),
        ("buff_slots", schema::BUFF_SLOTS as i32),
        ("play_delay_ticks", schema::PLAY_DELAY_TICKS),
    ];
    for (key, value) in ints {
        s.insert(key.to_owned(), json!(value));
    }
    s.insert("header_fields".to_owned(), json!(names::header_fields()));
    s.insert("entity_fields".to_owned(), json!(names::entity_fields()));
    s.insert("info_fields".to_owned(), json!(names::INFO_FIELDS));
    s.insert("flag_names".to_owned(), json!(names::FLAG_NAMES));
    s.insert("refusal_names".to_owned(), json!(names::refusal_names()));
    s.insert("fault_names".to_owned(), json!(names::FAULT_NAMES));
    s.insert("state_names".to_owned(), json!(names::STATE_NAMES));
    s.insert("play_kind_names".to_owned(), json!(names::PLAY_KIND_NAMES));
    s.insert("play_flag_names".to_owned(), json!(names::PLAY_FLAG_NAMES));
    let scales: Map<String, Value> = names::scales().iter().map(|(k, v)| ((*k).to_owned(), json!(v))).collect();
    s.insert("scales".to_owned(), Value::Object(scales));
    let mut root = Map::new();
    root.insert("schema".to_owned(), Value::Object(s));
    if let Some(config) = config {
        // The mask and id rules stand apart from the schema: they move values, not the layout.
        root.insert("mask_version".to_owned(), json!(config.mask_version));
        root.insert("id_version".to_owned(), json!(schema::ID_VERSION));
        root.insert(
            "config".to_owned(),
            json!({
                "decision_ticks": config.decision_ticks,
                "level": config.level,
                "tower_level": config.tower_level,
                "max_ticks": config.max_ticks,
            }),
        );
    }
    if let Some(vocabulary) = vocabulary {
        root.insert("vocabulary".to_owned(), vocabulary.to_json());
    }
    root
}

impl VecEnv {
    pub fn metadata_json(&self) -> String {
        let shared = self.shared();
        let mut root = metadata(Some(&shared.config), Some(&shared.vocabulary));
        let (min, max) = self.autoreset_seeds();
        root.insert("autoreset_seeds".to_owned(), json!({ "min": min, "max": max }));
        serde_json::to_string_pretty(&Value::Object(root)).expect("a JSON object")
    }
}
