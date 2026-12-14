//! One champion on the arena as the champion slot's step event reports it.

use crate::battle::unit::world_events::values::{b, i, l, s};
use crate::battle::unit::world_observer::EventValue;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChampionView {
    pub name: String,
    pub row: String,
    pub deploy_index: i32,
    pub state: i32,
    pub pending: bool,
    pub warning: i32,
    pub tags: i64,
    pub cloned: bool,
}

impl ChampionView {
    /// The record as the event log renders a list item of an event argument (components at depth 0).
    pub fn value(&self) -> EventValue {
        EventValue::obj(vec![
            ("name", s(&self.name)),
            ("row", s(&self.row)),
            ("deployIndex", i(self.deploy_index)),
            ("state", i(self.state)),
            ("pending", b(self.pending)),
            ("warning", i(self.warning)),
            ("tags", l(self.tags)),
            ("cloned", b(self.cloned)),
        ])
    }
}
