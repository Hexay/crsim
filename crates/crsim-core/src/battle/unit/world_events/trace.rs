//! The libg-keyed trace: `trace!(w, "LibgName", entity, args..)` records one call per site while
//! `trace_on`, each named by a libg function (tests/trace_names.rs), so a site maps to its libg
//! address. Off, a site costs one branch.
//! Kept out of the `events` stream, whose shape the corpus gate compares.

use super::WorldEvents;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TraceArg {
    Int(i64),
    Str(String),
}

impl From<i32> for TraceArg {
    fn from(v: i32) -> Self {
        TraceArg::Int(v.into())
    }
}

impl From<u32> for TraceArg {
    fn from(v: u32) -> Self {
        TraceArg::Int(v.into())
    }
}

impl From<i64> for TraceArg {
    fn from(v: i64) -> Self {
        TraceArg::Int(v)
    }
}

impl From<usize> for TraceArg {
    fn from(v: usize) -> Self {
        TraceArg::Int(v as i64)
    }
}

impl From<bool> for TraceArg {
    fn from(v: bool) -> Self {
        TraceArg::Int(v.into())
    }
}

/// `None` is -1, as libg's absent ids read.
impl From<Option<i32>> for TraceArg {
    fn from(v: Option<i32>) -> Self {
        TraceArg::Int(v.unwrap_or(-1).into())
    }
}

impl From<&str> for TraceArg {
    fn from(v: &str) -> Self {
        TraceArg::Str(v.to_owned())
    }
}

impl From<String> for TraceArg {
    fn from(v: String) -> Self {
        TraceArg::Str(v)
    }
}

impl From<&String> for TraceArg {
    fn from(v: &String) -> Self {
        TraceArg::Str(v.clone())
    }
}

/// One traced call: `draw` is the count of draws the tick had kept before it, which orders the call among
/// the tick's `rng` draws.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TraceCall {
    pub tick: i32,
    pub draw: usize,
    pub name: &'static str,
    pub entity: i32,
    pub args: Vec<TraceArg>,
}

impl WorldEvents {
    pub fn trace_on(&mut self, on: bool) {
        self.tracing = on;
    }

    #[inline(always)]
    pub fn tracing(&self) -> bool {
        self.tracing
    }

    pub fn trace(&mut self, call: TraceCall) {
        self.traced.push(call);
    }

    /// The calls since the last drain.
    pub fn drain_trace(&mut self) -> Vec<TraceCall> {
        std::mem::take(&mut self.traced)
    }
}

/// `trace!(world, "LibgName", entity_id, args..)`: records the call while the world traces; the name must
/// be a libg function name. Arguments are only evaluated while tracing.
#[macro_export]
macro_rules! trace {
    ($w:expr, $name:literal, $entity:expr $(, $arg:expr)* $(,)?) => {
        if $w.events.tracing() {
            let call = $crate::battle::unit::world_events::trace::TraceCall {
                tick: $w.tick,
                draw: $w.random.kept_draws(),
                name: $name,
                entity: $entity,
                args: vec![$($crate::battle::unit::world_events::trace::TraceArg::from($arg)),*],
            };
            $w.events.trace(call);
        }
    };
}
