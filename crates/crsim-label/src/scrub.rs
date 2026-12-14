//! The scrub marker: a replay copy whose account low words are not the recorded ones carries the top-level
//! field `"scrubbed": {"ids": "salted"}`, written by the replay intake on its copies.
//!
//! The low word joins the opening deal's shuffle draw, so a marked copy plays a battle that never happened, often
//! without any refusal: labels and outcomes refuse it. Copies that keep the real low word (the private triage
//! copies, injected references whose fake ids the client itself played) carry no marker.

use serde_json::Value;

pub const MARKER: &str = "scrubbed";

/// `(feature, input)` of a marked replay's refusal; None for an unmarked one.
pub fn refusal(replay: &Value) -> Option<(String, String)> {
    let marker = replay.get(MARKER)?;
    let ids = marker.get("ids").and_then(Value::as_str).unwrap_or("rewritten");
    let feature = format!(
        "a scrubbed replay copy, whose account low words are {ids} (the low word joins the deck shuffle, so it plays \
         a battle that never happened; label the copy that keeps the real ids)"
    );
    Some((feature, format!("{MARKER}.ids={ids}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_a_marked_replay_is_refused() {
        assert!(refusal(&json!({"battle": {}, "endTick": 10})).is_none());
        let (feature, input) = refusal(&json!({"battle": {}, MARKER: {"ids": "salted"}})).expect("refused");
        assert!(feature.contains("salted") && !feature.contains(": "), "{feature}");
        assert_eq!(input, "scrubbed.ids=salted");
    }
}
