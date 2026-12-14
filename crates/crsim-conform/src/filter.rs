//! Narrows dump lines to what a check covers before they are compared: events by name, and
//! observation entities by id range (the towers take the first character ids, 5000000-5000005).

use serde_json::Value;

use crate::dump::Parsed;

#[derive(Clone, Debug, Default)]
pub struct Filter {
    pub drop_events: Vec<String>,
    /// When set, only events of these names are compared.
    pub keep_events: Option<Vec<String>>,
    /// When set, only observation entities whose id is in this inclusive range are compared.
    pub entity_ids: Option<(i64, i64)>,
}

impl Filter {
    pub fn is_empty(&self) -> bool {
        self.drop_events.is_empty() && self.keep_events.is_none() && self.entity_ids.is_none()
    }

    /// `LO-HI`, or `none` for an empty range.
    pub fn parse_ids(text: &str) -> Result<(i64, i64), String> {
        if text == "none" {
            return Ok((1, 0));
        }
        let (lo, hi) = text.split_once('-').ok_or_else(|| format!("{text} is not LO-HI"))?;
        let parse = |s: &str| s.parse::<i64>().map_err(|e| format!("{text}: {e}"));
        Ok((parse(lo)?, parse(hi)?))
    }

    fn compares(&self, event: &str) -> bool {
        !self.drop_events.iter().any(|d| d == event)
            && self.keep_events.as_ref().is_none_or(|k| k.iter().any(|n| n == event))
    }

    /// The line with the filtered parts removed. A non-empty filter re-serializes every line, so
    /// both dumps' bytes come from the same writer.
    pub fn apply(&self, mut line: Parsed) -> Parsed {
        if self.is_empty() {
            return line;
        }
        if line.stream == "events"
            && let Some(Value::Array(events)) = line.value.get_mut("events")
        {
            events.retain(|e| e.get("e").and_then(Value::as_str).is_none_or(|n| self.compares(n)));
        }
        if line.stream == "obs"
            && let Some((lo, hi)) = self.entity_ids
            && let Some(Value::Array(entities)) = line.value.get_mut("entities")
        {
            entities.retain(|e| e.get("id").and_then(Value::as_i64).is_some_and(|id| (lo..=hi).contains(&id)));
        }
        line.raw = line.value.to_string();
        line
    }
}
