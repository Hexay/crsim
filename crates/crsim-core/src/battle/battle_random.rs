//! The battle's random source: a 32-bit xorshift (13, 17 arithmetic, 5) over one shared state.

/// One draw as the draw log records it: `[range, result, caller]`, the caller being the
/// call-site label (`Class.method:line`) every call site names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draw {
    pub range: i32,
    pub result: i32,
    pub caller: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BattleRandom {
    state: i32,
    /// Draws since the last `drain_draws`, kept only while `Some`.
    draws: Option<Vec<Draw>>,
}

impl BattleRandom {
    pub fn new(state: i32) -> Self {
        BattleRandom { state, draws: None }
    }

    pub fn state(&self) -> i32 {
        self.state
    }

    /// A value in `[0, range)`; below one, 0 without stepping. A state of 0 steps as -1, and the
    /// draw is the step's wrapping magnitude modulo the range, both unsigned. `caller` is the
    /// call-site label, for the draw log only.
    pub fn next(&mut self, range: i32, caller: &'static str) -> i32 {
        if range < 1 {
            self.record(range, 0, caller);
            return 0;
        }
        let mut s = if self.state == 0 { -1 } else { self.state };
        s ^= s.wrapping_shl(13);
        s ^= s >> 17;
        s ^= s.wrapping_shl(5);
        self.state = s;
        let magnitude = s.wrapping_abs() as u32;
        let result = (magnitude % range as u32) as i32;
        self.record(range, result, caller);
        result
    }

    /// A fresh generator from `state` in place of this one, keeping the draw log, so draws before and
    /// after a reseed land in one log.
    pub fn reseed(&mut self, state: i32) {
        self.state = state;
    }

    /// Starts keeping draws.
    pub fn keep_draws(&mut self) {
        self.draws = Some(Vec::new());
    }

    /// Stops keeping draws and drops the log.
    pub fn stop_draws(&mut self) {
        self.draws = None;
    }

    /// How many draws are kept since the last drain (0 when draws are not kept).
    pub fn kept_draws(&self) -> usize {
        self.draws.as_ref().map_or(0, Vec::len)
    }

    /// The draws since the last drain; empty when draws are not kept.
    pub fn drain_draws(&mut self) -> Vec<Draw> {
        self.draws.as_mut().map(std::mem::take).unwrap_or_default()
    }

    fn record(&mut self, range: i32, result: i32, caller: &'static str) {
        if let Some(draws) = &mut self.draws {
            draws.push(Draw { range, result, caller });
        }
    }
}
