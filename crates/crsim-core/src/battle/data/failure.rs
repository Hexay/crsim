//! The errors record and action building raise, as one error type.
//! `Unsupported` is a refusal; `Mistyped` is ActionRows' MistypedField, which `Build::action`
//! rewraps as a refusal naming the row; `Argument` and `State` are failed argument and state
//! checks (checkArgument, checkState).

use std::fmt;

use crsim_tables::Refusal;
use crsim_tables::battle::data::game_tables::StateError;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    Unsupported(Refusal),
    Mistyped(String),
    Argument(String),
    State(String),
}

pub type Built<T> = Result<T, Failure>;

impl Failure {
    pub fn unsupported(message: impl Into<String>) -> Self {
        Failure::Unsupported(Refusal::new(message))
    }

    pub fn argument(message: impl Into<String>) -> Self {
        Failure::Argument(message.into())
    }

    pub fn message(&self) -> &str {
        match self {
            Failure::Unsupported(r) => r.message(),
            Failure::Mistyped(m) | Failure::Argument(m) | Failure::State(m) => m,
        }
    }

    /// The error's class name, as traces print it.
    pub fn error_class(&self) -> &'static str {
        match self {
            Failure::Unsupported(_) => "UnsupportedOperation",
            Failure::Mistyped(_) => "MistypedField",
            Failure::Argument(_) => "IllegalArgument",
            Failure::State(_) => "IllegalState",
        }
    }
}

/// `checkArgument(ok, message)`.
pub fn check_argument(ok: bool, message: impl FnOnce() -> String) -> Built<()> {
    if ok { Ok(()) } else { Err(Failure::Argument(message())) }
}

/// `checkState(ok, message)`.
pub fn check_state(ok: bool, message: impl FnOnce() -> String) -> Built<()> {
    if ok { Ok(()) } else { Err(Failure::State(message())) }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.error_class(), self.message())
    }
}

impl std::error::Error for Failure {}

impl From<Refusal> for Failure {
    fn from(r: Refusal) -> Self {
        Failure::Unsupported(r)
    }
}

impl From<StateError> for Failure {
    fn from(e: StateError) -> Self {
        Failure::State(e.0)
    }
}
