//! One step of a king tower's activation, as its observer hears it.

use super::world_observer::EventValue;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActivationKind {
    Condition,
    ActivatingStarted,
    Effect,
    ActivatingFinished,
    ActivatingRemoved,
}

impl ActivationKind {
    pub fn name(self) -> &'static str {
        match self {
            ActivationKind::Condition => "CONDITION",
            ActivationKind::ActivatingStarted => "ACTIVATING_STARTED",
            ActivationKind::Effect => "EFFECT",
            ActivationKind::ActivatingFinished => "ACTIVATING_FINISHED",
            ActivationKind::ActivatingRemoved => "ACTIVATING_REMOVED",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActivationEvent {
    pub kind: ActivationKind,
    pub phase: i32,
    pub damaged: bool,
    pub tower_destroyed: bool,
}

impl ActivationEvent {
    pub fn of(kind: ActivationKind, phase: i32) -> Self {
        ActivationEvent { kind, phase, damaged: false, tower_destroyed: false }
    }

    pub fn value(&self) -> EventValue {
        EventValue::obj(vec![
            ("damaged", EventValue::Bool(self.damaged)),
            ("kind", EventValue::Str(self.kind.name().to_owned())),
            ("phase", EventValue::int(self.phase)),
            ("towerDestroyed", EventValue::Bool(self.tower_destroyed)),
        ])
    }
}
