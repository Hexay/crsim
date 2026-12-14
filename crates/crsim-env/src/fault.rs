//! The fault boundary: what an env step that panicked is reported as;
//! a battle core call runs inside `core()`, which re-raises its panic as a `CoreFailure` payload.

use std::any::Any;
use std::panic::{self, AssertUnwindSafe};
use std::sync::Once;

use crsim_core::battle::data::failure::Failure;
use crsim_tables::Refusal;

use crate::schema;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    Refusal,
    Bug,
    EnvBug,
}

impl Kind {
    pub fn code(self) -> i32 {
        match self {
            Kind::Refusal => schema::FAULT_REFUSAL,
            Kind::Bug => schema::FAULT_BUG,
            Kind::EnvBug => schema::FAULT_ENV_BUG,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Refusal => "REFUSAL",
            Kind::Bug => "BUG",
            Kind::EnvBug => "ENV_BUG",
        }
    }
}

/// A battle core failure: its error class and message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoreFailure {
    pub error_class: String,
    pub message: String,
}

impl CoreFailure {
    pub fn unsupported(&self) -> bool {
        self.error_class == "UnsupportedOperation"
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnvFault {
    pub kind: Kind,
    pub error_class: String,
    pub message: String,
    pub signature: String,
    pub tick: i32,
}

const SIGNATURE_MESSAGE: usize = 240;

impl EnvFault {
    /// `EnvFault.of(thrown, tick)` over a caught panic payload.
    pub fn of(payload: &(dyn Any + Send), tick: i32) -> Self {
        let (kind, error_class, message) = match payload.downcast_ref::<CoreFailure>() {
            Some(core) => {
                let kind = if core.unsupported() { Kind::Refusal } else { Kind::Bug };
                (kind, core.error_class.clone(), core.message.clone())
            }
            None => (Kind::EnvBug, "Runtime".to_owned(), panic_message(payload)),
        };
        let signature = signature(kind, &error_class, &message);
        EnvFault { kind, error_class, message, signature, tick }
    }
}

/// The frame is "?": a Rust panic carries no stack.
fn signature(kind: Kind, error_class: &str, message: &str) -> String {
    let mut shape = String::with_capacity(message.len());
    let mut chars = message.chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_ascii_digit() || c == '-' && chars.peek().is_some_and(char::is_ascii_digit) {
            while chars.peek().is_some_and(char::is_ascii_digit) {
                chars.next();
            }
            shape.push('#');
        } else {
            shape.push(c);
        }
    }
    let shape: String = shape.chars().take(SIGNATURE_MESSAGE).collect();
    format!("{} {error_class}: {shape} at ?", kind.name().to_lowercase())
}

pub fn panic_message(payload: &(dyn Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_owned()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else if let Some(r) = payload.downcast_ref::<Refusal>() {
        r.message().to_owned()
    } else if let Some(c) = payload.downcast_ref::<CoreFailure>() {
        c.message.clone()
    } else {
        "a panic".to_owned()
    }
}

fn failure_of(payload: Box<dyn Any + Send>) -> CoreFailure {
    let error_class = if payload.is::<Refusal>() {
        "UnsupportedOperation"
    } else if payload.is::<CoreFailure>() {
        return *payload.downcast::<CoreFailure>().expect("checked");
    } else {
        "Runtime"
    };
    CoreFailure { error_class: error_class.to_owned(), message: panic_message(&*payload) }
}

/// Runs a battle core call: its panic comes back out as a `CoreFailure`.
pub fn core<T>(f: impl FnOnce() -> T) -> T {
    match panic::catch_unwind(AssertUnwindSafe(f)) {
        Ok(value) => value,
        Err(payload) => panic::panic_any(failure_of(payload)),
    }
}

/// A core call whose `UnsupportedOperation` passes through to the env (a giving it
/// does not model): `Err` for that, any other panic re-raised as a `CoreFailure`.
pub fn core_or_unsupported<T>(f: impl FnOnce() -> T) -> Result<T, CoreFailure> {
    match panic::catch_unwind(AssertUnwindSafe(f)) {
        Ok(value) => Ok(value),
        Err(payload) => {
            let failure = failure_of(payload);
            if failure.unsupported() { Err(failure) } else { panic::panic_any(failure) }
        }
    }
}

/// A core build's `Failure` raised as a `CoreFailure` panic.
pub fn built<T>(result: Result<T, Failure>) -> T {
    match result {
        Ok(value) => value,
        Err(failure) => panic::panic_any(CoreFailure {
            error_class: failure.error_class().to_owned(),
            message: failure.message().to_owned(),
        }),
    }
}

/// An argument check of the env (IllegalArgument / IllegalState).
pub fn env_error(message: impl Into<String>) -> ! {
    panic::panic_any(message.into())
}

static QUIET: Once = Once::new();

/// Leaves out the default hook's report for the panics the fault boundary catches.
pub fn quiet_panics() {
    QUIET.call_once(|| {
        let default = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            let payload = info.payload();
            if !(payload.is::<Refusal>() || payload.is::<CoreFailure>()) {
                default(info);
            }
        }));
    });
}

/// Runs an env call at the fault boundary: `Err` is its panic's payload, for `EnvFault::of`.
pub fn caught<T>(f: impl FnOnce() -> T) -> Result<T, Box<dyn Any + Send>> {
    panic::catch_unwind(AssertUnwindSafe(f))
}
