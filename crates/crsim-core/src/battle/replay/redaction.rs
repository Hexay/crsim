//! Masks a replay doc's account ids out of the scenario reader's messages. A refusal
//! quotes the input that holds it, and replay docs carry real account ids (input_summary, cmd/evt
//! idHi/idLo, avatar and clan ids), so every message that leaves the reader names paths, never ids.

use std::collections::BTreeSet;

use crsim_tables::JNode;

use crate::battle::data::failure::Failure;
use crate::battle::replay::replay_format::INPUT_SUMMARY;
use crate::battle::replay::scenario_error::{ScenarioError, UnsupportedScenario};
use crsim_tables::Refusal;

/// Fields whose numbers are account (or clan) ids wherever they sit in a doc.
const ID_FIELDS: [&str; 9] =
    ["idHi", "idLo", "id_hi", "id_lo", "accountID", "accountId", "account_id", "clan_id_hi", "clan_id_lo"];

/// Shorter numbers (a small idHi) are left: masking them would hit ticks and levels, and alone they
/// identify no one.
const MIN_DIGITS: usize = 5;

pub const MASK: &str = "#";

/// The id numbers of one doc, masked wherever a message spells one as a whole number.
#[derive(Debug, Default)]
pub struct Redaction(BTreeSet<String>);

impl Redaction {
    pub fn of(doc: JNode<'_>) -> Self {
        let mut ids = BTreeSet::new();
        collect(doc, false, &mut ids);
        Redaction(ids)
    }

    pub fn text(&self, text: &str) -> String {
        if self.0.is_empty() {
            return text.to_owned();
        }
        let mut out = String::with_capacity(text.len());
        let mut run = String::new();
        for c in text.chars().chain(std::iter::once('\0')) {
            if c.is_ascii_digit() {
                run.push(c);
                continue;
            }
            out.push_str(if self.0.contains(&run) { MASK } else { &run });
            run.clear();
            if c != '\0' {
                out.push(c);
            }
        }
        out
    }

    pub fn error(&self, e: ScenarioError) -> ScenarioError {
        match e {
            ScenarioError::Unsupported(u) => {
                ScenarioError::Unsupported(UnsupportedScenario::new(self.text(&u.feature), self.text(&u.input)))
            }
            ScenarioError::Failure(f) => ScenarioError::Failure(match f {
                Failure::Unsupported(r) => Failure::Unsupported(Refusal::new(self.text(r.message()))),
                Failure::Mistyped(m) => Failure::Mistyped(self.text(&m)),
                Failure::Argument(m) => Failure::Argument(self.text(&m)),
                Failure::State(m) => Failure::State(self.text(&m)),
            }),
        }
    }
}

fn collect(node: JNode<'_>, ids: bool, out: &mut BTreeSet<String>) {
    if node.is_integral_number() {
        let digits = node.as_text().trim_start_matches('-').to_owned();
        if ids && digits.len() >= MIN_DIGITS {
            out.insert(digits);
        }
    } else if node.is_textual() {
        let text = node.as_text();
        if ids && text.len() >= MIN_DIGITS && text.bytes().all(|b| b.is_ascii_digit()) {
            out.insert(text);
        }
    } else if node.is_array() {
        node.elements().for_each(|e| collect(e, ids, out));
    } else if node.is_object() {
        for (name, value) in node.fields() {
            collect(value, ids || name == INPUT_SUMMARY || ID_FIELDS.contains(&name), out);
        }
    }
}
