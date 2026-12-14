//! The fields 17.456 replays add (`replay_format::V17_456`). The player-data fields are
//! pinned to the one value seen until a replay shows another and native battles say what it does;
//! the input telemetry (`input_summary`, a play's `drag`) is read and ignored, natively inert.

use crsim_tables::JNode;

use super::constants::NO_EMOTES_CHOICES;
use super::{ReplayScenario, required};
use crate::battle::data::client_17_456;
use crate::battle::replay::json_text::json_text;
use crate::battle::replay::scenario_error::Scenario;

/// Field, pinned value: -1 on both sides of the first 17.456 dump (a Training Camp battle).
const PLAYER_DATA_PINS: [(&str, &str); 2] = [("rgptwhl", "-1"), ("rgptwhr", "-1")];
const NO_SKIN_CHOICES: i32 = 0;

pub(super) use crate::battle::replay::replay_format::{DRAG, INPUT_SUMMARY};
use crate::battle::replay::replay_format::INPUT_SUMMARY_FIELDS;

/// Raw and peeled playbacks of two Ladder replays (4 and 6 dragged plays) are identical natively.
const TELEMETRY: &str = "ignored: input telemetry, natively inert (17.456)";

impl ReplayScenario {
    /// Battle_addPlayerData (0xffd094) draws a tower skin among the selected ones (`sk.ss`), none without any.
    /// One or many step the stream once and only the skin reads which.
    pub(super) fn skin_choices(&self, entry: JNode<'_>) -> i32 {
        let unselected = entry.get("sk").is_some_and(|sk| sk.get("ss").is_none_or(|ss| ss.size() == 0));
        if unselected && client_17_456::plays(self.tables.version()) { NO_SKIN_CHOICES } else { NO_EMOTES_CHOICES }
    }

    /// Refuses a 17.456 player-data entry whose added fields hold anything but their pinned value.
    pub(super) fn pin_17_456_player_data(&mut self, entry: JNode<'_>, field: &str) -> Scenario<()> {
        if !client_17_456::plays(self.tables.version()) {
            return Ok(());
        }
        for (name, pinned) in PLAYER_DATA_PINS {
            let value = required(entry, name)?;
            if json_text(value) != pinned {
                self.refuse(
                    format!("a value of {name} other than {pinned}, whose effect on a 17.456 battle is not established"),
                    format!("{field}.{name}={}", json_text(value)),
                )?;
            }
            self.put(format!("battle.hbd[i].{name}"), format!("pinned: {pinned} (17.456)"));
        }
        Ok(())
    }

    /// Reads the root `input_summary`: an array of per-player entries with known fields of known
    /// types. Its values are account ids, so a refusal names the path and the type, never the value.
    pub(super) fn input_summary(&mut self, scenario: JNode<'_>) -> Scenario<()> {
        let summary = required(scenario, INPUT_SUMMARY)?;
        if !summary.is_array() {
            return self.refuse(format!("an {INPUT_SUMMARY} that is not an array"), format!("{INPUT_SUMMARY} ({})", summary.node_type()));
        }
        let known: Vec<&str> = INPUT_SUMMARY_FIELDS.iter().map(|(n, _)| *n).collect();
        for (i, entry) in summary.elements().enumerate() {
            let at = format!("{INPUT_SUMMARY}[{i}]");
            if !entry.is_object() {
                self.refuse(format!("an {INPUT_SUMMARY} entry that is not an object"), format!("{at} ({})", entry.node_type()))?;
                continue;
            }
            self.only_fields(entry, &at, &known)?;
            for (name, boolean) in INPUT_SUMMARY_FIELDS {
                let Some(value) = entry.get(name) else { continue };
                if (boolean && !value.is_boolean()) || (!boolean && !value.is_integral_number()) {
                    let wanted = if boolean { "boolean" } else { "integer" };
                    self.refuse(format!("a non-{wanted} {name}"), format!("{at}.{name} ({})", value.node_type()))?;
                }
            }
        }
        self.put(INPUT_SUMMARY, TELEMETRY);
        Ok(())
    }

    /// Reads a 17.456 play's `drag`, a boolean; any other version's play has none (its field list refuses it).
    pub(super) fn drag(&mut self, body: JNode<'_>, field: &str) -> Scenario<()> {
        let Some(value) = body.get(DRAG).filter(|_| client_17_456::plays(self.tables.version())) else {
            return Ok(());
        };
        if !value.is_boolean() {
            return self.refuse(format!("a non-boolean {DRAG}"), format!("{field}.{DRAG} ({})", value.node_type()));
        }
        self.put(format!("cmd[i].c.{DRAG}"), TELEMETRY);
        Ok(())
    }
}
