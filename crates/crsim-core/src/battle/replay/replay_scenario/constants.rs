//! ReplayScenario's constants: table names, the game mode headers, the packed item's fields and
//! the mapping texts more than one reading shares.

use indexmap::IndexMap;

use crate::battle::r#match::match_side::MatchSide;

pub const IDS_PER_TABLE: i32 = 1_000_000;

pub(super) const SUPPORT_CARD_TABLE: i32 = 159;

pub const SUPPORT_RARITIES: &str = "support_rarities";

pub const RARITIES: &str = "rarities";

/// A set: printed sorted, else only looked up.
pub const BUILT_TOWER_SELECTIONS: [&str; 4] = [
    "King_PrincessTowers",
    "King_CannonTowers",
    "King_KnifeTowers",
    "King_ChefTowers",
];

/// `UNBUILT_TOWER_SELECTIONS.get(name)`.
pub(super) fn unbuilt_tower_selection(name: &str) -> Option<&'static str> {
    (name == "GoblinQueen_SpawnAbility")
        .then_some("the Goblin Queen's towers, a selection the game data marks not in use")
}

pub const KING_LEVEL: i32 = 1;

pub const GENERATED_KING_LEVEL: i32 = 0;

pub const GAME_MODES: &str = "game_modes";

/// A game mode's header: the battle fields it pins, by name.
pub type Header = IndexMap<String, String>;

fn header(pairs: [(&str, &str); 3]) -> Header {
    pairs
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect()
}

pub fn ladder_header() -> Header {
    header([("gmt", "1"), ("lvlcap", "0"), ("trail", "170000000")])
}

pub(super) fn path_of_legends_header() -> Header {
    header([("gmt", "13"), ("lvlcap", "16"), ("trail", "-1")])
}

pub(super) fn training_header() -> Header {
    header([("gmt", "17"), ("lvlcap", "0"), ("trail", "170000000")])
}

pub const CARD_LEVEL_ADJUSTMENT: &str = "CardLevelAdjustment";

pub const LADDER_LEVELS: &str = "Ladder";

pub const TOURNAMENT: &str = "Tournament";

/// The tps values a Friendly battle under an event is established on: 2, a challenge's, and 0, a
/// Showdown_Friendly's (native recording 20261128-124018).
pub const FRIENDLY_EVENT_TPS: [&str; 2] = ["2", "0"];

// Native-derived.
/// The tps values a TeamVsTeam battle under a Friendly event is established on: the Friendly ones plus
/// 1, inert (natives 20261202-081015 and -081810 carry 1 and run byte-exact with it read as 2).
pub const TEAM_FRIENDLY_EVENT_TPS: [&str; 3] = ["2", "0", "1"];

// Native-derived.
/// The gmt of a Friendly battle with no event that native playback of a server replay establishes,
/// each with tps 1; its trail and te are carried (no battle input).
pub const FRIENDLY_PLAIN_GMTS: [&str; 4] = ["2", "3", "4", "19"];
/// gmt 2, a player-made tournament's battle (native 062114): the tournament id it carries.
pub const TOURNAMENT_GMT: &str = "2";
pub const TOURNAMENT_ID_FIELDS: [&str; 2] = ["gr_id_hi", "gr_id_lo"];
pub const TOURNAMENT_ID_CARRIED: &str = "carried: the id of the tournament the battle is in (no battle input)";
/// (gmt, whether te is the event's id) of a Friendly battle under an event that the server writes
/// with tps 1 (te -1 otherwise), established the same way.
pub const FRIENDLY_EVENT_PLAIN_GMTS: [(&str, bool); 3] = [("3", false), ("4", true), ("19", false)];
// Native-derived.
/// The tps such a battle carries, both inert: 1, and 0 (gmt 4 Chaos_1v1_Draft, native 20261208-130858 exact up to
/// a Valkyrie_crazy_2 spawn crsim lacks, through two augment waves).
pub const FRIENDLY_EVENT_PLAIN_TPS: [&str; 2] = ["1", "0"];
// Native-derived.
/// gmt 19 (a draft under a Friendly event) writes t1s = t2s, one of these; inert (natives 20261202-091346,
/// -092307, -093151, -094234, -095053, -095921 run byte-exact with them read as 0); with no event too (craft
/// T1C 20261203-143302).
pub const FRIENDLY_EVENT_SCORED_GMT: &str = "19";
pub const FRIENDLY_EVENT_SCORES: [&str; 2] = ["0", "1"];

pub(super) fn friendly_plain_header(gmt: &str, trail: &str, te: &str) -> Option<Header> {
    FRIENDLY_PLAIN_GMTS.contains(&gmt).then(|| {
        let mut h = header([("gmt", gmt), ("lvlcap", "0"), ("trail", trail)]);
        h.insert("te".to_owned(), te.to_owned());
        h
    })
}

pub const FRIENDLY: &str = "Friendly";

pub const TOURNAMENT_MAX_EXP_LEVEL: &str = "TOURNAMENT_MAX_EXP_LEVEL";

pub const EXP_LEVELS: &str = "exp_levels";

pub const TOURNAMENT_LEVEL_INDEX: &str = "TournamentLevelIndex";

pub const EVENT_DECK: &str = "EventDeck";

pub const CARD_LEVEL_MIN_UNDER_FRIENDLY: &str = "consumed: the card level minimum, inert under the Friendly \
     card level adjustment, which sets every level itself (walk: a cardlvlmin 15 Friendly ends in band)";

pub const DECK_LEVEL_UNDER_FRIENDLY: &str = "carried: under the Friendly card level adjustment the \
     game puts every deck card at its rarity's TournamentLevelIndex, plus its RelativeLevel, plus \
     1, and reads none of the replay's levels";

pub const TOWER_LEVEL_UNDER_FRIENDLY: &str = "carried: under the Friendly card level adjustment the \
     game puts the king and the towers at the SummonerLevel of the exp level the global \
     TOURNAMENT_MAX_EXP_LEVEL names, and reads none of the replay's levels";

pub const DECK_SELECTION: &str = "DeckSelection";

pub const COLLECTION: &str = "Collection";

pub const EVENT_CARRIED: &str = "carried: the event the Ladder battle is played under, its id \
     equal to te; the game reads an event only for a draft's cards, which a mode of the Collection \
     or EventDeck deck selection does not run";

pub const TRAIL_UNDER_EVENT: &str = "carried: under an event, the trail the battle counts for, \
     presentation and progress; no battle rule of game mode type 1 or 16 reads it";

pub const CARD_LEVEL_MIN_READ: &str = "consumed: the card level minimum, 0 for none, at most the \
     top level of every rarity of rarities and support_rarities; each deck card and each side's \
     tower selection below it is raised to it (ScenarioPlan.raisedDeckLevels, raisedTowers: the \
     princess towers at the minimum), never lowered, and the king (its player data's level) is not \
     raised; a play runs at its item's level, its deck card's as given or as raised; a Mirror's or \
     a variant card's play of a raised card is unsupported";

pub const STANDARD_TILE_MAP: &str = "tilemaps/tilemap.csv";

pub const ARENA_CARRIED: &str =
    "carried: the players' trophy arena, presentation; the map is the location's";

pub const AVATAR_ARENA_CARRIED: &str = "carried: the player's arena, a row of the arenas table \
     (its table id times a million plus its index), kept in the plan and written back as read; any \
     other id is unsupported; no battle input";

/// `ScenarioWriter.ARENAS`.
pub(super) const ARENAS: &str = "arenas";

pub(super) const ITEM_FIELD_MASK: i32 = 0xf;

pub const ITEM_OPTION_SHIFT: u32 = 4;

pub(super) const ITEM_OPTION_MASK: i32 = 0x7;

pub const ITEM_COUNT_SHIFT: u32 = 7;

pub(super) const ITEM_COUNT_MASK: i32 = 0x7;

pub const ITEM_LEVEL_SHIFT: u32 = 10;

pub(super) const ITEM_LEVEL_MASK: i32 = 0x7f;

pub(super) const ITEM_COSMETIC_SHIFT: u32 = 17;

pub(super) const ITEM_COSMETIC_MASK: i32 = 0x3;

pub const ITEM_FLAGS_SHIFT: u32 = 19;

pub(super) const ITEM_FLAGS_MASK: i32 = 0x7;

pub(super) const MODELLED_SLOT_FLAGS: i32 = MatchSide::EVOLUTION_SLOT | MatchSide::HERO_SLOT;

pub const ITEM_INDEX_SHIFT: u32 = 22;

pub(super) const ITEM_INDEX_MASK: i32 = 0x3f;

pub const ITEM_COST_SHIFT: u32 = 28;

pub(super) const MIRROR_COLUMN: &str = "Mirror";

pub(super) const CUSTOM_CLASS_COLUMN: &str = "CustomClassType";

pub const NO_EMOTES: &str = "{\"em\":{\"oe\":[],\"de\":[]}}";

pub const NO_EMOTES_CHOICES: i32 = 1;

pub(super) use crate::battle::r#match::ladder_match::GAME_MODE as LADDER_GAME_MODE;
pub(super) use crate::battle::unit::standard1v1_battle::PLAY_DELAY_TICKS;

/// `packed >>> shift`.
pub(super) fn ushr(packed: i32, shift: u32) -> i32 {
    ((packed as u32) >> shift) as i32
}
