//! A scenario feature the simulator cannot run, with the input that holds it; and
//! `ScenarioError`, what the scenario reader returns: this, or a `Failure` (IllegalArgument,
//! IllegalState, UnsupportedOperation).

use std::fmt;

use crsim_tables::Refusal;
use crsim_tables::battle::data::game_tables::StateError;

use crate::battle::data::failure::Failure;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnsupportedScenario {
    pub feature: String,
    pub input: String,
}

impl UnsupportedScenario {
    pub fn new(feature: impl Into<String>, input: impl Into<String>) -> Self {
        UnsupportedScenario {
            feature: feature.into(),
            input: input.into(),
        }
    }

    /// The feature, then the input.
    pub fn message(&self) -> String {
        format!("{}: {}", self.feature, self.input)
    }

    /// The refusal the error is to a caller that does not tell it from UnsupportedOperation.
    pub fn refusal(&self) -> Refusal {
        Refusal::new(self.message())
    }
}

impl fmt::Display for UnsupportedScenario {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message())
    }
}

impl std::error::Error for UnsupportedScenario {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScenarioError {
    Unsupported(UnsupportedScenario),
    Failure(Failure),
}

pub type Scenario<T> = Result<T, ScenarioError>;

impl ScenarioError {
    pub fn unsupported(feature: impl Into<String>, input: impl Into<String>) -> Self {
        ScenarioError::Unsupported(UnsupportedScenario::new(feature, input))
    }

    pub fn argument(message: impl Into<String>) -> Self {
        ScenarioError::Failure(Failure::argument(message))
    }

    /// The error's message.
    pub fn message(&self) -> String {
        match self {
            ScenarioError::Unsupported(e) => e.message(),
            ScenarioError::Failure(f) => f.message().to_owned(),
        }
    }

    /// The error's kind name.
    pub fn error_class(&self) -> &'static str {
        match self {
            ScenarioError::Unsupported(_) => "UnsupportedScenario",
            ScenarioError::Failure(f) => f.error_class(),
        }
    }

    /// The error as a refusal, its message kept.
    pub fn into_refusal(self) -> Refusal {
        match self {
            ScenarioError::Unsupported(e) => e.refusal(),
            ScenarioError::Failure(Failure::Unsupported(r)) => r,
            ScenarioError::Failure(f) => Refusal::new(f.message()),
        }
    }
}

impl fmt::Display for ScenarioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.error_class(), self.message())
    }
}

impl std::error::Error for ScenarioError {}

impl From<UnsupportedScenario> for ScenarioError {
    fn from(e: UnsupportedScenario) -> Self {
        ScenarioError::Unsupported(e)
    }
}

impl From<Failure> for ScenarioError {
    fn from(f: Failure) -> Self {
        ScenarioError::Failure(f)
    }
}

impl From<Refusal> for ScenarioError {
    fn from(r: Refusal) -> Self {
        ScenarioError::Failure(Failure::Unsupported(r))
    }
}

impl From<StateError> for ScenarioError {
    fn from(e: StateError) -> Self {
        ScenarioError::Failure(Failure::from(e))
    }
}
