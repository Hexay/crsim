//! The capture block a recording tool writes into a replay: the client, data version and content
//! sha it was recorded on, and when.

use crsim_tables::JNode;

use super::content_fields;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplayCapture {
    pub client_version: Option<String>,
    pub content_version: Option<String>,
    pub content_sha: String,
    pub captured_at: Option<String>,
}

pub const FIELD: &str = "capture";

pub const CLIENT_VERSION: &str = "client_version";

pub const CONTENT_VERSION: &str = content_fields::CONTENT_VERSION;

pub const CONTENT_SHA: &str = content_fields::CONTENT_SHA;

pub const CAPTURED_AT: &str = "captured_at";

pub const FIELDS: [&str; 4] = [CLIENT_VERSION, CONTENT_VERSION, CONTENT_SHA, CAPTURED_AT];

pub const OBSERVER_SIDE: &str = "observer_side";

impl ReplayCapture {
    pub fn of(replay: JNode<'_>) -> Option<ReplayCapture> {
        let block = replay.get(FIELD)?;
        if !block.is_object() || !block.path(CONTENT_SHA).is_textual() {
            return None;
        }
        Some(ReplayCapture {
            client_version: text(block, CLIENT_VERSION),
            content_version: text(block, CONTENT_VERSION),
            content_sha: block.path(CONTENT_SHA).as_text(),
            captured_at: text(block, CAPTURED_AT),
        })
    }

    pub fn recorded_on(&self) -> String {
        format!(
            "client {}, data version {} (content sha {})",
            self.client_version.as_deref().unwrap_or("not named"),
            self.content_version.as_deref().unwrap_or("not named"),
            self.content_sha
        )
    }
}

fn text(block: JNode<'_>, field: &str) -> Option<String> {
    block
        .get(field)
        .filter(|value| value.is_textual())
        .map(|value| value.as_text())
}
