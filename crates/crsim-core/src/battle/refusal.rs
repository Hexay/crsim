//! A refusal (an unsupported case) inside a step, as a typed panic payload caught once by the
//! runner; `catch_refusal` serves the sites that catch a refusal and continue.

use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};

pub use crsim_tables::Refusal;

/// Refuses inside a step: panics with a formatted `Refusal` payload.
#[macro_export]
macro_rules! refuse {
    ($($arg:tt)*) => {
        ::std::panic::panic_any($crate::battle::refusal::Refusal::new(format!($($arg)*)))
    };
}

/// Runs `f`: a refusal comes back as `Err`; any other panic keeps unwinding.
pub fn catch_refusal<T>(f: impl FnOnce() -> T) -> Result<T, Refusal> {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(value) => Ok(value),
        Err(payload) => match payload.downcast::<Refusal>() {
            Ok(refusal) => Err(*refusal),
            Err(other) => resume_unwind(other),
        },
    }
}
