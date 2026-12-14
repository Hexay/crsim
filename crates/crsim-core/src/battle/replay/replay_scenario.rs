//! Reads a replay or generated scenario into a ScenarioPlan, refusing what the simulator cannot run.
//! Split: constants.rs the constants and shared texts; translate.rs translate; header.rs the game
//! mode, event and location; players.rs player data, slot flags and avatars; rows.rs towers, row
//! lookups and the capture block; plays.rs commands; special_plays.rs Mirror and variant plays;
//! items.rs the checks of a played item against the one the battle builds; teams.rs the 2v2
//! (TvT) reading, native-derived; best_of.rs a best-of match's decks and deck picks.

mod augment;
mod best_of;
mod clan_war;
mod constants;
mod default_towers;
mod doc_17_456;
mod draft;
mod draft_offers;
mod pick;
mod header;
pub mod heist;
mod items;
mod level_cap;
mod location;
mod players;
mod plays;
mod rows;
mod special_plays;
mod teams;
mod translate;

use std::sync::Arc;

use crsim_tables::JNode;
use crsim_tables::battle::data::game_tables::GameTables;
use indexmap::IndexMap;

pub use best_of::BEST_OF_DECKS;
pub use constants::*;
pub use teams::{PLAYERS, TEAM_PLAYER_TYPE, TEAM_SPAWN_GROUP, TEAM_TILE_MAP};

use super::command_types::CommandTypes;
use super::json_text::json_text;
use super::replay_format::{self, ReplayFormat};
use super::scenario_shape::ScenarioShape;
use super::redaction::Redaction;
use super::scenario_plan::ScenarioPlan;
use super::scenario_error::{Scenario, ScenarioError};
use crate::battle::data::battle_records::BattleRecords;
use crate::battle::data::failure::Failure;

/// The mapping of each scenario field read to what became of it, in the order first read.
pub type Mapping = IndexMap<String, String>;

pub struct ReplayScenario {
    tables: Arc<GameTables>,
    records: BattleRecords,
    mapping: Mapping,
    command_types: Option<CommandTypes>,
    format: Option<&'static ReplayFormat>,
    shape: ScenarioShape,
    king_levels: Vec<i32>,
    friendly_level: i32,
    /// A CompetitiveLeagues battle's [level cap, card level minimum]; 0 for none (level_cap.rs).
    level_cap: [i32; 2],
    /// The game mode row the scenario is played under, whose timeline the match runs.
    played_mode: String,
    excluded_evolutions: Vec<Vec<String>>,
    refusals: Refusals,
    /// The players the battle seats: 2, or 4 in a 2v2 (teams.rs).
    players: usize,
    /// The decks are a draft's picks (draft.rs read_draft, pick.rs read_pick): the pick command type read.
    drafted: Option<i32>,
    /// A best-of match (best_of.rs): each side's decks end to end, read with their deck pick commands.
    best_of: bool,
    /// An augment mode's selection commands as read (augment.rs).
    augment_selections: Vec<super::scenario_plan::AugmentSelection>,
}

/// `ReplayScenario.Refusal`: one feature a survey found unsupported, and the input holding it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplayScenarioRefusal {
    pub feature: String,
    pub input: String,
}

/// The `refusals` list and `refuse`, shared with NpcBattle and NpcDeck as their refusal sink.
/// None outside a survey, where a refusal fails the scenario.
#[derive(Debug, Default)]
pub struct Refusals(pub Option<Vec<ReplayScenarioRefusal>>);

impl Refusals {
    /// `refuse(feature, input)`.
    pub fn refuse(&mut self, feature: impl Into<String>, input: impl Into<String>) -> Scenario<()> {
        match &mut self.0 {
            None => Err(ScenarioError::unsupported(feature, input)),
            Some(found) => {
                found.push(ReplayScenarioRefusal {
                    feature: feature.into(),
                    input: input.into(),
                });
                Ok(())
            }
        }
    }
}

impl ReplayScenario {
    /// `ReplayScenario(tables)`: a replay.
    pub fn replay(tables: &Arc<GameTables>) -> Self {
        Self::new(tables, ScenarioShape::Replay)
    }

    /// `ReplayScenario(tables, shape)`: the tables' version's command types.
    pub fn new(tables: &Arc<GameTables>, shape: ScenarioShape) -> Self {
        Self::with_command_types(tables, CommandTypes::of(Some(tables.version())), shape)
    }

    /// `ReplayScenario(tables, commandTypes, shape)`; `ReplayScenario(tables, commandTypes)` is this
    /// with `ScenarioShape::Replay`.
    pub fn with_command_types(
        tables: &Arc<GameTables>,
        command_types: Option<CommandTypes>,
        shape: ScenarioShape,
    ) -> Self {
        let format = if shape == ScenarioShape::Generated {
            ReplayFormat::generated(Some(tables.version()))
        } else {
            Some(ReplayFormat::or_shared(Some(tables.version())))
        };
        ReplayScenario {
            tables: Arc::clone(tables),
            records: BattleRecords::new(Arc::clone(tables)),
            mapping: Mapping::new(),
            command_types,
            format,
            shape,
            king_levels: Vec::new(),
            friendly_level: 0,
            level_cap: [0, 0],
            played_mode: LADDER_GAME_MODE.to_owned(),
            excluded_evolutions: Vec::new(),
            refusals: Refusals::default(),
            players: 2,
            drafted: None,
            best_of: false,
            augment_selections: Vec::new(),
        }
    }

    pub fn mapping(&self) -> &Mapping {
        &self.mapping
    }

    /// `translate(scenario)`, its error text with the doc's account ids masked (redaction.rs).
    pub fn translate(&mut self, scenario: JNode<'_>) -> Scenario<ScenarioPlan> {
        self.translate_unredacted(scenario).map_err(|e| Redaction::of(scenario).error(e))
    }

    /// Every refusal translate meets, reading on past each; a failure that stops the reading is
    /// the last, its input "the reading stops here".
    pub fn survey(&mut self, scenario: JNode<'_>) -> Vec<ReplayScenarioRefusal> {
        self.refusals = Refusals(Some(Vec::new()));
        let result = self.translate(scenario);
        let redaction = Redaction::of(scenario);
        let mut found: Vec<ReplayScenarioRefusal> = (self.refusals.0.take().unwrap_or_default().into_iter())
            .map(|r| ReplayScenarioRefusal { feature: redaction.text(&r.feature), input: redaction.text(&r.input) })
            .collect();
        match result {
            Ok(_) => {}
            Err(ScenarioError::Unsupported(e)) => found.push(ReplayScenarioRefusal {
                feature: e.feature,
                input: e.input,
            }),
            Err(ScenarioError::Failure(f)) => found.push(ReplayScenarioRefusal {
                feature: f.message().to_owned(),
                input: "the reading stops here".to_owned(),
            }),
        }
        self.refusals = Refusals(None);
        found
    }

    fn format(&self) -> &'static ReplayFormat {
        self.format.expect("translate refuses a scenario with no format first")
    }

    fn refuse(&mut self, feature: impl Into<String>, input: impl Into<String>) -> Scenario<()> {
        self.refusals.refuse(feature, input)
    }

    fn put(&mut self, field: impl Into<String>, what: impl Into<String>) {
        self.mapping.insert(field.into(), what.into());
    }

    fn pin(&mut self, node: JNode<'_>, field: &str, expected: &str) -> Scenario<()> {
        let value = required(node, field)?;
        if json_text(value) != expected {
            self.refuse(
                format!("a value of {field} other than {expected}, which has no production input"),
                format!("{field}={}", json_text(value)),
            )?;
        }
        self.put(field, format!("pinned: {expected}"));
        Ok(())
    }

    fn events(&mut self, scenario: JNode<'_>) -> Scenario<()> {
        for (index, event) in required(scenario, "evt")?.elements().enumerate() {
            let field = format!("evt[{index}]");
            self.only_fields(event, &field, &replay_format::EVENT_FIELDS)?;
            let kind = required(event, "type")?;
            if !kind.is_int() || !replay_format::EVENT_TYPES.contains(&kind.as_int()) {
                self.refuse(
                    format!(
                        "an event of a type other than {}, whose effect on the battle is not \
                         established",
                        sorted_list(&replay_format::EVENT_TYPES)
                    ),
                    format!("{field}.type={}", json_text(kind)),
                )?;
            }
        }
        self.put(
            "evt",
            format!(
                "carried: the replay's events, each of type {} with the fields {}; no battle \
                 input, any other type unsupported",
                sorted_list(&replay_format::EVENT_TYPES),
                sorted_list(&replay_format::EVENT_FIELDS)
            ),
        );
        Ok(())
    }

    fn only_fields(&mut self, node: JNode<'_>, where_: &str, known: &[&str]) -> Scenario<()> {
        for name in node.field_names() {
            if !known.contains(&name) {
                self.refuse(
                    format!("the field {name}, which has no mapping"),
                    format!("{where_}.{name}"),
                )?;
            }
        }
        Ok(())
    }
}

/// `with(names, more...)`: `more`, then `names`.
fn with<'a>(names: impl IntoIterator<Item = &'a str>, more: &[&'a str]) -> Vec<&'a str> {
    let mut all = more.to_vec();
    all.extend(names);
    all
}

fn required<'a>(node: JNode<'a>, field: &str) -> Scenario<JNode<'a>> {
    node.get(field)
        .ok_or_else(|| ScenarioError::argument(format!("the scenario has no {field}")))
}

/// The failure where a required value is absent.
fn null_pointer(what: &str) -> ScenarioError {
    ScenarioError::Failure(Failure::State(format!("NullPointer: {what}")))
}

/// The items sorted, as `[a, b]`.
fn sorted_list<T: Ord + Clone + std::fmt::Display>(items: &[T]) -> String {
    let mut sorted = items.to_vec();
    sorted.sort();
    super::npc_deck::bracket_list(&sorted)
}
