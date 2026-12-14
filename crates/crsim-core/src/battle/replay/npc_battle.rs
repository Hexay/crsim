//! An NPC battle's reading: the Training mode's NPC row, its side, and its predefined deck.

use crsim_tables::JNode;
use crsim_tables::battle::data::game_row::GameRow;
use crsim_tables::battle::data::game_tables::GameTables;

use super::json_text::{json_text, json_text_or_null};
use super::npc_deck::{self, Deck, NpcDeck, PREDEFINED_DECKS};
use super::replay_format;
use super::replay_scenario::{GAME_MODES, IDS_PER_TABLE, Mapping, Refusals};
use super::scenario_error::Scenario;

pub const NPCS: &str = "npcs";

pub const TRAINING: &str = "Training";

pub const NPC_ACCOUNT: i32 = -1;

// Iterated in declaration order; no result may depend on that order.
const NPC_CARRIED: [(&str, &str); 16] = [
    (
        "StartingMana",
        "not applied with NPC_f false: the NPC starts at the timeline's StartingElixir",
    ),
    (
        "ManaRegenMs",
        "not applied with NPC_f false: the NPC regenerates at the timeline's",
    ),
    ("ManaRegenMsEnd", "not applied with NPC_f false, as ManaRegenMs"),
    ("ManaRegenMsOvertime", "not applied with NPC_f false, as ManaRegenMs"),
    (
        "Seed",
        "the replay's rndSeed is read after the battle's setup, which sets it",
    ),
    ("Name", "the row's name"),
    ("TID", "presentation"),
    ("BannerBG", "presentation"),
    ("BannerFG", "presentation"),
    ("StartTaunt", "presentation"),
    ("OwnTowerDestroyedTaunt", "presentation"),
    ("HighlightTargetsOnManaFull", "presentation"),
    ("Trophies", "progress"),
    ("CanReplay", "whether the battle log keeps a replay"),
    ("FullDeckNotNeeded", "matchmaking"),
    ("TrainingMatchAllowed", "matchmaking"),
];

// Iterated in declaration order; no result may depend on that order.
const NPC_UNSET: [&str; 3] = ["ManaReserve", "WizardHpMultiplier", "PveWaveData"];

pub struct NpcBattle<'s> {
    tables: &'s GameTables,
    mapping: &'s mut Mapping,
    refuse: &'s mut Refusals,
}

impl<'s> NpcBattle<'s> {
    pub fn new(tables: &'s GameTables, mapping: &'s mut Mapping, refuse: &'s mut Refusals) -> Self {
        NpcBattle {
            tables,
            mapping,
            refuse,
        }
    }

    pub fn read(&mut self, battle: JNode<'_>) -> Scenario<Option<Deck>> {
        let id = battle.get(replay_format::NPC_FIELD);
        let flag = battle.get(replay_format::NPC_FLAG_FIELD);
        let mode_id = battle.path("gamemode");
        let mode = self.row(GAME_MODES, mode_id.as_int())?;
        let training = mode.is_some_and(|m| m.name() == TRAINING);
        let Some(id) = id else {
            if let Some(flag) = flag {
                self.refuse
                    .refuse("an NPC flag without an NPC", format!("battle.NPC_f={}", json_text(flag)))?;
            }
            if training {
                self.refuse.refuse(
                    format!("the game mode {TRAINING} without an NPC, which no battle has established"),
                    format!("battle.gamemode={}", json_text(mode_id)),
                )?;
            }
            return Ok(None);
        };
        if !training {
            self.refuse.refuse(
                format!("an NPC in a game mode other than {TRAINING}, which no battle has established"),
                format!("battle.NPC={}, battle.gamemode={}", json_text(id), json_text(mode_id)),
            )?;
        }
        if flag.is_none_or(|f| !f.is_boolean() || f.as_boolean()) {
            self.refuse.refuse(
                "an NPC flag other than false, whose effect on the NPC's elixir is not established",
                format!("battle.NPC_f={}", json_text_or_null(flag)),
            )?;
        }
        self.mapping.insert(
            format!("battle.{}", replay_format::NPC_FLAG_FIELD),
            "pinned: false".to_owned(),
        );
        let names = self.tables.table_names();
        if ![NPCS, PREDEFINED_DECKS].iter().all(|t| names.iter().any(|n| n == t)) {
            self.refuse.refuse(
                format!(
                    "an NPC, which the tables of data version {} cannot name: they hold no {NPCS} \
                     or {PREDEFINED_DECKS} table",
                    self.tables.version()
                ),
                format!("battle.NPC={}", json_text(id)),
            )?;
            return Ok(None);
        }
        let npc = if id.is_int() { self.row(NPCS, id.as_int())? } else { None };
        let Some(npc) = npc else {
            self.refuse.refuse(
                format!("an NPC that is no row of the {NPCS} table"),
                format!("battle.NPC={}", json_text(id)),
            )?;
            return Ok(None);
        };
        let side = self.npc_side(battle)?;
        if side < 0 {
            return Ok(None);
        }
        self.check_npc(npc, battle, side)?;
        let decks = self.tables.table(PREDEFINED_DECKS)?;
        let deck_name = npc.string("PredefinedDeck")?;
        if !decks.has(&deck_name) {
            self.refuse.refuse(
                "an NPC whose PredefinedDeck names no deck",
                format!("npcs.{}", npc.name()),
            )?;
            return Ok(None);
        }
        let deck = NpcDeck::new(self.tables, self.mapping, self.refuse).read(
            decks.row(&deck_name)?,
            side,
            battle.path(&format!("deck{side}")),
        )?;
        self.mapping.insert(
            format!("battle.{}", replay_format::NPC_FIELD),
            format!(
                "consumed: the NPC, a row of the {NPCS} table, only in game mode {TRAINING}; its \
                 side is the avatar of account -1/-1, whose deck is its PredefinedDeck \
                 (NpcBattle), held by the player's client as no card: an empty hand, its plays \
                 not gated on the hand"
            ),
        );
        for (column, what) in NPC_CARRIED {
            self.mapping
                .insert(format!("npcs.{column}"), format!("carried: {what}"));
        }
        Ok(deck)
    }

    fn npc_side(&mut self, battle: JNode<'_>) -> Scenario<i32> {
        let mut side = -1;
        let mut found = 0;
        for s in 0..2 {
            let avatar = battle.path(&format!("avatar{s}"));
            if avatar.path("accountID.hi").as_int_or(0) == NPC_ACCOUNT
                && avatar.path("accountID.lo").as_int_or(0) == NPC_ACCOUNT
            {
                side = s;
                found += 1;
            }
        }
        if found != 1 {
            self.refuse.refuse(
                format!("an NPC battle with {found} avatars of the NPC's account -1/-1, not one"),
                "battle.avatarN.accountID",
            )?;
            return Ok(-1);
        }
        Ok(side)
    }

    fn check_npc(&mut self, npc: &GameRow, battle: JNode<'_>, side: i32) -> Scenario<()> {
        let where_ = format!("npcs.{}", npc.name());
        for column in npc.columns().keys() {
            let known = NPC_CARRIED.iter().any(|(c, _)| c == column)
                || NPC_UNSET.contains(&column.as_str())
                || column == "Location"
                || column == "ExpLevel"
                || column == "PredefinedDeck";
            if !known {
                self.refuse.refuse(
                    format!("the NPC column {column}, which has no mapping"),
                    where_.clone(),
                )?;
            }
        }
        for column in NPC_UNSET {
            if npc_deck::set(npc, column) {
                self.refuse.refuse(
                    format!("the NPC column {column}, whose effect is not established"),
                    where_.clone(),
                )?;
            }
        }
        let location = self.row("locations", battle.path("location").as_int())?;
        if location.is_none() || location.map(GameRow::name) != Some(npc.string("Location")?.as_str()) {
            self.refuse.refuse(
                "an NPC whose Location is not the battle's location",
                format!("{where_}.Location"),
            )?;
        }
        let exp_level = battle.path(&format!("avatar{side}")).path("expLevel").as_int();
        if exp_level != npc.int_value("ExpLevel")? {
            self.refuse.refuse(
                format!(
                    "an NPC avatar whose exp level is not its NPC row's ExpLevel {}",
                    npc.int_value("ExpLevel")?
                ),
                format!("battle.avatar{side}.expLevel={exp_level}"),
            )?;
        }
        self.mapping.insert(
            "npcs.Location".to_owned(),
            "checked: the battle's location".to_owned(),
        );
        self.mapping.insert(
            "npcs.ExpLevel".to_owned(),
            "checked: the NPC avatar's expLevel, no battle input".to_owned(),
        );
        Ok(())
    }

    fn row(&self, table: &str, id: i32) -> Scenario<Option<&'s GameRow>> {
        let rows = self.tables.table(table)?;
        if (id / IDS_PER_TABLE).to_string() != rows.id() {
            return Ok(None);
        }
        Ok(rows.rows().find(|row| row.index() == id % IDS_PER_TABLE))
    }
}
