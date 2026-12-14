//! Writes a battle as a replay of the tables' data version, the document ReplayScenario reads.
//! Split: scenario_writer/plan.rs the battle as a plan; document.rs the decks, players' data and
//! commands; rows.rs the arenas, location and row ids; teams.rs the header for 2 or 4 players.

mod document;
mod plan;
mod rows;
mod teams;

use std::sync::Arc;

use crsim_tables::battle::data::game_tables::GameTables;
use indexmap::IndexMap;
use serde_json::{Map, Value};

use self::document::ability_command;
use super::command_types::CommandTypes;
use super::replay_capture;
use super::replay_format::{self, ReplayFormat};
use super::replay_scenario;
use super::scenario_plan::{Ability, Play, ScenarioPlan};
use crate::battle::data::failure::{Built, Failure};
use crate::battle::data::game_versions;

const DECK_CARD_TABLES: [&str; 3] = ["spells_characters", "spells_buildings", "spells_other"];

const REPEATED_CARD_TABLES: [&str; 2] = ["spells_hero_form", "spells_evolved"];

const SUPPORT_CARDS: &str = "support_cards";

const LOCATIONS: &str = "locations";

pub const ARENAS: &str = "arenas";

/// A JSON object with its fields in the order first put.
type Node = Map<String, Value>;

#[derive(Clone)]
pub struct ScenarioWriter {
    tables: Arc<GameTables>,
}

/// A plan's command, a play or an ability command, as `write` orders them.
enum Ordered<'a> {
    Play(&'a Play),
    Ability(&'a Ability),
}

impl ScenarioWriter {
    pub fn new(tables: &Arc<GameTables>) -> Self {
        ScenarioWriter { tables: Arc::clone(tables) }
    }

    /// `write(plan)`: no last tick.
    pub fn write(&self, plan: &ScenarioPlan) -> Built<Value> {
        self.write_until(plan, -1)
    }

    /// `write(plan, endTick)`: the replay document, with `endTick` written when it is not -1.
    pub fn write_until(&self, plan: &ScenarioPlan, end_tick: i32) -> Built<Value> {
        let version = self.tables.version();
        let Some(types) = CommandTypes::of(Some(version)) else {
            return Err(Failure::unsupported(format!(
                "a replay of data version {version}, whose command types are not established"
            )));
        };
        if plan.hidden_side != ScenarioPlan::NONE_HIDDEN {
            return Err(Failure::unsupported(
                "a battle whose recording client holds one side's deck hidden (an NPC's or a live \
                 opponent's), whose replay is not written",
            ));
        }
        let team = self.battle_header(plan)?;
        let format = ReplayFormat::or_shared(Some(version));
        let mut document = Node::new();
        put(&mut document, "rndSeed", plan.seed);
        put(&mut document, "time", 0);
        if end_tick >= 0 {
            put(&mut document, "endTick", end_tick);
        }
        let mut battle = Node::new();
        let header = replay_scenario::ladder_header();
        put(&mut battle, "gmt", team.gmt);
        put(&mut battle, "plt", team.plt);
        put(&mut battle, "t1s", 0);
        put(&mut battle, "t2s", 0);
        put(&mut battle, "gamemode", team.game_mode);
        put(&mut battle, "hm", false);
        put(&mut battle, "lvlcap", header_int(&header, "lvlcap"));
        put(&mut battle, "stp", 0);
        put(&mut battle, "trail", header_int(&header, "trail"));
        put(&mut battle, "te", team.te);
        put(&mut battle, "tps", team.tps);
        put(&mut battle, "arena", 0);
        if format.ladder_events {
            put(&mut battle, replay_format::CARD_LEVEL_MIN_FIELD, plan.card_level_minimum);
        } else if plan.card_level_minimum != 0 {
            return Err(Failure::unsupported(format!(
                "a card level minimum of {}, which a replay of data version {version} does not carry",
                plan.card_level_minimum
            )));
        }
        pins(&mut battle, &format.battle_pins)?;
        if format.battle_carried.contains_key(replay_format::SEB_FIELD) {
            put(&mut battle, replay_format::SEB_FIELD, false);
        }
        for side in 0..players(plan) {
            battle.insert(format!("deck{side}"), Value::Object(self.deck(plan, side, format, team.spawn_group_column)?));
            let mut avatar = Node::new();
            put(&mut avatar, "accountID.hi", plan.accounts[side][0]);
            put(&mut avatar, "accountID.lo", plan.accounts[side][1]);
            pins(&mut avatar, &format.avatar_pins)?;
            put(&mut avatar, "name", format!("Side {side}"));
            put(&mut avatar, "arena", self.arena_id(&plan.arenas, players(plan), side)?);
            battle.insert(format!("avatar{side}"), Value::Object(avatar));
        }
        put(&mut battle, "location", self.location_on(team.tile_map)?);
        if let Some(id) = team.event {
            let mut event = Node::new();
            put(&mut event, "id", id);
            battle.insert(replay_format::EVENT_FIELD.to_owned(), Value::Object(event));
        }
        battle.insert("hbd".to_owned(), Value::Array(self.player_data(plan, format)?));
        document.insert("battle".to_owned(), Value::Object(battle));
        let mut ordered: Vec<Ordered<'_>> = plan.plays.iter().map(Ordered::Play).collect();
        ordered.extend(plan.abilities.iter().map(Ordered::Ability));
        ordered.sort_by_key(command_index);
        let mut commands = Vec::new();
        for command in ordered {
            commands.push(Value::Object(match command {
                Ordered::Play(play) => self.play_command(play, plan, &types)?,
                Ordered::Ability(ability) => ability_command(ability, plan, &types),
            }));
        }
        document.insert("cmd".to_owned(), Value::Array(commands));
        document.insert("evt".to_owned(), Value::Array(Vec::new()));
        pins(&mut document, &format.root_pins)?;
        // GameTables always holds a content sha, so no null check.
        if let Some(client) = client_of(version) {
            let mut capture = Node::new();
            put(&mut capture, replay_capture::CLIENT_VERSION, client);
            put(&mut capture, replay_capture::CONTENT_VERSION, version);
            put(&mut capture, replay_capture::CONTENT_SHA, self.tables.content_sha());
            document.insert(replay_capture::FIELD.to_owned(), Value::Object(capture));
        }
        Ok(Value::Object(document))
    }
}

/// The plan's player count, one deck each.
fn players(plan: &ScenarioPlan) -> usize {
    plan.decks.len()
}

fn client_of(data_version: &str) -> Option<&'static str> {
    if game_versions::CLIENT_16_635_1_DATA.contains(&data_version) {
        return Some(game_versions::CLIENT_16_635_1);
    }
    None
}

fn command_index(command: &Ordered<'_>) -> i32 {
    match command {
        Ordered::Play(play) => play.index,
        Ordered::Ability(ability) => ability.index,
    }
}

fn header_int(header: &replay_scenario::Header, field: &str) -> i32 {
    header[field].parse().expect("a header pin is an int")
}

/// `ObjectNode.put(field, value)`: a field put again keeps its place.
fn put(node: &mut Node, field: &str, value: impl Into<Value>) {
    node.insert(field.to_owned(), value.into());
}

fn pins(node: &mut Node, pins: &IndexMap<String, String>) -> Built<()> {
    for (field, value) in pins {
        node.insert(field.clone(), json(value)?);
    }
    Ok(())
}

fn json(text: &str) -> Built<Value> {
    serde_json::from_str(text)
        .map_err(|_| Failure::State(format!("a pinned value that is not JSON: {text}")))
}
