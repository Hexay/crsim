//! The fields a data version's replays write beyond the shared ones: the values pinned, the
//! fields carried, and which readings (player data, events, NPC battles) the version takes.

use std::collections::HashMap;
use std::sync::LazyLock;

use indexmap::IndexMap;

use crate::battle::data::game_versions;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplayFormat {
    pub data_version: String,
    pub root_pins: IndexMap<String, String>,
    pub events: bool,
    pub battle_pins: IndexMap<String, String>,
    pub battle_carried: IndexMap<String, String>,
    pub avatar_pins: IndexMap<String, String>,
    pub avatar_carried: IndexMap<String, String>,
    pub account_high_optional: bool,
    pub deck_carried: Vec<String>,
    pub card_carried: Vec<String>,
    pub selection_pins: IndexMap<String, String>,
    pub selection_carried: Vec<String>,
    pub player_data: Option<Vec<String>>,
    pub cosmetic_carried: bool,
    pub excluded_evolutions: bool,
    pub ladder_events: bool,
    pub npc_battles: bool,
}

pub const NPC_FIELD: &str = "NPC";

pub const NPC_FLAG_FIELD: &str = "NPC_f";

/// A set: printed sorted, else only looked up.
pub const EVENT_TYPES: [i32; 4] = [1, 3, 5, 10];

/// A set: printed sorted, else only looked up.
pub const EVENT_FIELDS: [&str; 6] = ["type", "id_hi", "id_lo", "ticks", "params", "coords"];

pub const KING_LEVEL_FIELD: &str = "kt";

pub const EXCLUDED_EVOLUTIONS_FIELD: &str = "es";

pub const EVENT_FIELD: &str = "event";

pub const EVENT_GAME_MODE_TYPE: &str = "16";

pub const CARD_LEVEL_MIN_FIELD: &str = "cardlvlmin";

pub const SEB_FIELD: &str = "seb";

pub const TRAIL_PROGRESS_FIELD: &str = "trl";

pub const CPL_FIELD: &str = "cpl";

/// The 14.593.1 fields: the shared base generated cases and unknown versions read by (no 14.593 data is kept).
pub static V14_593_1: LazyLock<ReplayFormat> = LazyLock::new(|| ReplayFormat {
    data_version: "14.593.1".to_owned(),
    root_pins: IndexMap::new(),
    events: false,
    battle_pins: IndexMap::new(),
    battle_carried: IndexMap::new(),
    avatar_pins: ordered(&["expLevel", "1", "npc", "false"]),
    avatar_carried: IndexMap::new(),
    account_high_optional: false,
    deck_carried: Vec::new(),
    card_carried: Vec::new(),
    selection_pins: ordered(&["t", "0", "c", "1"]),
    selection_carried: Vec::new(),
    player_data: None,
    cosmetic_carried: false,
    excluded_evolutions: false,
    ladder_events: false,
    npc_battles: false,
});

/// The 16.402.18 fields, kept only as the base 16.635.1 derives from (no 16.402 data is kept).
static V16_402_18: LazyLock<ReplayFormat> = LazyLock::new(|| ReplayFormat {
    data_version: "16.402.18".to_owned(),
    root_pins: ordered(&["srq", "[]", "srs", "[]"]),
    events: true,
    battle_pins: ordered(&["cardlvlmin", "0", "rrb", "false", "seb", "false"]),
    battle_carried: ordered(&[
        "rkd",
        "the Path of Legends header of a Ranked1v1_NewArena replay, matchmaking and presentation: \
         the battle plays the same with it as a Ladder battle",
    ]),
    avatar_pins: ordered(&["npc", "false"]),
    avatar_carried: ordered(&[
        "expLevel",
        "the player's experience level, no battle input: the king's level is its player data's kt",
        "expPoints",
        "presentation",
        "totalExpPoints",
        "presentation",
        "clan_name",
        "presentation",
        "clan_id_hi",
        "presentation",
        "clan_id_lo",
        "presentation",
        "badge",
        "presentation",
        "welo",
        "presentation",
        "scr",
        "presentation",
        "spi",
        "presentation",
        "spt",
        "presentation",
        "lti",
        "presentation",
        "birth_date",
        "presentation",
        "rnk_sc",
        "the player's Path of Legends score, presentation: the battle plays the same with it as a \
         Ladder battle",
    ]),
    account_high_optional: true,
    deck_carried: strings(&["hdr"]),
    card_carried: strings(&["pr", "sc", "hsc"]),
    selection_pins: ordered(&["t", "0"]),
    selection_carried: strings(&["c", "newu", "newf"]),
    player_data: Some(strings(&[
        KING_LEVEL_FIELD,
        "em",
        "sk",
        "bn",
        "br",
        "brp",
        "egr",
        "npc",
        "hcl",
        "dts",
        "dbi",
        "ptix",
        "rrsmr",
        "ts",
        "sa",
    ])),
    cosmetic_carried: true,
    excluded_evolutions: false,
    ladder_events: false,
    npc_battles: false,
});

pub static V16_635_1: LazyLock<ReplayFormat> = LazyLock::new(|| {
    V16_402_18
        .with_excluded_evolutions(game_versions::DATA_16_635_3)
        .with_ladder_events()
        .with_seb_carried()
        .with_player_data_field(CPL_FIELD)
        .with_npc_battles()
});

/// 17.456's root input telemetry, written as [] and read as ignored (replay_scenario/doc_17_456.rs).
pub const INPUT_SUMMARY: &str = "input_summary";

/// An `input_summary` entry's fields, each with whether it is a boolean (else an integer).
pub const INPUT_SUMMARY_FIELDS: [(&str, bool); 3] = [("idHi", false), ("idLo", false), ("had_any_drags", true)];

/// A 17.456 play's input telemetry, a boolean read as ignored.
pub const DRAG: &str = "drag";

/// 16.635's fields plus the three 17.456 adds (replay_scenario/doc_17_456.rs).
pub static V17_456: LazyLock<ReplayFormat> = LazyLock::new(|| {
    let mut format = V16_635_1.with_player_data_field("rgptwhl").with_player_data_field("rgptwhr");
    format.root_pins.insert(INPUT_SUMMARY.to_owned(), "[]".to_owned());
    format
});

static BY_VERSION: LazyLock<HashMap<String, ReplayFormat>> = LazyLock::new(by_version);

static GENERATED_BY_VERSION: LazyLock<HashMap<String, ReplayFormat>> =
    LazyLock::new(generated_by_version);

fn by_version() -> HashMap<String, ReplayFormat> {
    let mut by_version = HashMap::new();
    for version in game_versions::CLIENT_16_635_1_DATA {
        by_version.insert(version.to_owned(), V16_635_1.for_data_version(version));
    }
    by_version.extend(game_versions::CLIENT_17_456_261206_DATA.map(|v| (v.to_owned(), V17_456.for_data_version(v))));
    by_version
}

fn generated_by_version() -> HashMap<String, ReplayFormat> {
    let mut by_version = HashMap::new();
    for version in game_versions::CLIENT_16_635_1_DATA {
        by_version.insert(version.to_owned(), V14_593_1.for_data_version(version));
    }
    // Generated cases are the simulator's own input, read as every version's are.
    by_version.extend(game_versions::CLIENT_17_456_261206_DATA.map(|v| (v.to_owned(), V14_593_1.for_data_version(v))));
    by_version
}

impl ReplayFormat {
    pub fn of(data_version: Option<&str>) -> Option<&'static ReplayFormat> {
        data_version.and_then(|v| BY_VERSION.get(v))
    }

    pub fn or_shared(data_version: Option<&str>) -> &'static ReplayFormat {
        Self::of(data_version).unwrap_or(&V14_593_1)
    }

    pub fn generated(data_version: Option<&str>) -> Option<&'static ReplayFormat> {
        data_version.and_then(|v| GENERATED_BY_VERSION.get(v))
    }

    fn for_data_version(&self, version: &str) -> ReplayFormat {
        ReplayFormat {
            data_version: version.to_owned(),
            ..self.clone()
        }
    }

    fn with_excluded_evolutions(&self, version: &str) -> ReplayFormat {
        ReplayFormat {
            data_version: version.to_owned(),
            excluded_evolutions: true,
            ..self.clone()
        }
    }

    fn with_ladder_events(&self) -> ReplayFormat {
        let mut pins = self.battle_pins.clone();
        pins.shift_remove(CARD_LEVEL_MIN_FIELD);
        let mut data = self.player_data.clone().unwrap_or_default();
        data.push(TRAIL_PROGRESS_FIELD.to_owned());
        ReplayFormat {
            battle_pins: pins,
            player_data: Some(data),
            ladder_events: true,
            ..self.clone()
        }
    }

    fn with_player_data_field(&self, field: &str) -> ReplayFormat {
        let mut data = self.player_data.clone().unwrap_or_default();
        data.push(field.to_owned());
        ReplayFormat {
            player_data: Some(data),
            ..self.clone()
        }
    }

    fn with_seb_carried(&self) -> ReplayFormat {
        let mut pins = self.battle_pins.clone();
        pins.shift_remove(SEB_FIELD);
        let mut carried = self.battle_carried.clone();
        carried.insert(
            SEB_FIELD.to_owned(),
            "a header switch the game stores and writes back with the header, never read in a \
             battle; true in a challenge's replays"
                .to_owned(),
        );
        ReplayFormat {
            battle_pins: pins,
            battle_carried: carried,
            ..self.clone()
        }
    }

    fn with_npc_battles(&self) -> ReplayFormat {
        ReplayFormat {
            npc_battles: true,
            ..self.clone()
        }
    }

    pub fn king_level_from_player_data(&self) -> bool {
        self.player_data.is_some()
    }
}

fn ordered(pairs: &[&str]) -> IndexMap<String, String> {
    let mut map = IndexMap::new();
    for pair in pairs.chunks(2) {
        map.insert(pair[0].to_owned(), pair[1].to_owned());
    }
    map
}

fn strings(names: &[&str]) -> Vec<String> {
    names.iter().map(|&name| name.to_owned()).collect()
}
