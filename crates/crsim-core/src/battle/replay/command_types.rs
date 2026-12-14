//! The command type numbers a data version's replays give a card play and an ability command.

use std::collections::HashMap;
use std::sync::LazyLock;

use crate::battle::data::game_versions;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandTypes {
    pub data_version: String,
    pub play: i32,
    pub ability: i32,
}

static BY_VERSION: LazyLock<HashMap<String, CommandTypes>> = LazyLock::new(by_version);

fn by_version() -> HashMap<String, CommandTypes> {
    let mut by_version = HashMap::new();
    for version in game_versions::CLIENT_16_635_1_DATA {
        by_version.insert(version.to_owned(), CommandTypes::new(version, 153, 189));
    }
    // Native-derived: 16.635's 153 and 189, field for field, on 17.456 evidence.
    for version in game_versions::CLIENT_17_456_261206_DATA {
        by_version.insert(version.to_owned(), CommandTypes::new(version, 153, 189));
    }
    by_version
}

impl CommandTypes {
    pub fn new(data_version: &str, play: i32, ability: i32) -> Self {
        CommandTypes {
            data_version: data_version.to_owned(),
            play,
            ability,
        }
    }

    pub fn of(data_version: Option<&str>) -> Option<CommandTypes> {
        data_version.and_then(|v| BY_VERSION.get(v).cloned())
    }

    pub fn describe(&self, kind: i32) -> Option<&'static str> {
        if kind == self.play {
            return Some("a card play");
        }
        if kind == self.ability {
            return Some("an ability command");
        }
        None
    }
}
