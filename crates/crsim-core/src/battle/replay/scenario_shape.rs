//! Which kind of scenario a file is: a recorded battle's replay, or a generated case.

use crate::battle::data::failure::{Built, Failure};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScenarioShape {
    Replay,
    Generated,
}

impl ScenarioShape {
    pub const VALUES: [ScenarioShape; 2] = [ScenarioShape::Replay, ScenarioShape::Generated];

    pub fn id(self) -> &'static str {
        match self {
            ScenarioShape::Replay => "replay",
            ScenarioShape::Generated => "generated",
        }
    }

    pub fn of(id: &str) -> Built<ScenarioShape> {
        Self::VALUES
            .into_iter()
            .find(|shape| shape.id() == id)
            .ok_or_else(|| Failure::argument(format!("not a scenario shape: {id}")))
    }
}
