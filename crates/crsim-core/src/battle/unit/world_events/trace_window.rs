//! A tick window of the libg-keyed trace (`trace.rs`) written as JSONL, one line per call:
//! `{"tick","name","entity","args"}`, the step's `rng` draws interleaved where they fell as
//! `LogicRandom_rand` lines with `[range, result]`, the sim's `caller` and, where known, its `libg_caller`.

use std::io::Write;

use serde_json::{Value, json};

use super::trace::{TraceArg, TraceCall};
use crate::battle::battle_random::Draw;
use crate::battle::unit::battle_world::BattleWorld;

/// Draw caller prefixes and the libg function each one maps to.
pub const LIBG_CALLERS: [(&str, &str); 5] = [
    ("ProjectileEntity.launch", "Projectile_launch"),
    ("BattleWorld.castProjectiles", "Battle_castProjectiles"),
    ("libg.castProjectiles", "Battle_castProjectiles"),
    ("Augment.candidate", "AugmentComponent_offer"),
    ("Augment.rarity", "AugmentComponent_drawRarityBounded"),
];

pub struct TraceWindow<'a> {
    from: i32,
    to: i32,
    out: &'a mut dyn Write,
}

impl<'a> TraceWindow<'a> {
    /// `FROM..TO`, both ticks inclusive.
    pub fn parse(spec: &str) -> Result<(i32, i32), String> {
        let (a, b) = spec.split_once("..").ok_or_else(|| format!("--trace {spec}: want FROM..TO"))?;
        let tick = |s: &str| s.parse::<i32>().map_err(|e| format!("--trace {spec}: {e}"));
        Ok((tick(a)?, tick(b)?))
    }

    pub fn new(from: i32, to: i32, out: &'a mut dyn Write) -> Self {
        TraceWindow { from, to, out }
    }

    /// Before the step that runs tick `tick`: traces only inside the window.
    pub fn arm(&self, world: &mut BattleWorld, tick: i32) {
        world.events.trace_on(tick >= self.from && tick <= self.to);
    }

    /// After the step that ran tick `tick`: its calls, with `drawn` (the step's kept draws) interleaved.
    pub fn flush(&mut self, world: &mut BattleWorld, tick: i32, drawn: &[Draw]) -> std::io::Result<()> {
        let calls = world.events.drain_trace();
        if tick < self.from || tick > self.to {
            return Ok(());
        }
        for item in interleaved(&calls, drawn) {
            let line = match item {
                Ok(call) => call_line(tick, call),
                Err(draw) => draw_line(tick, draw),
            };
            writeln!(self.out, "{line}")?;
        }
        self.out.flush()
    }
}

/// `tick` is the observation tick of the step (draft ticks included); `wt` the world's own tick.
fn call_line(tick: i32, call: &TraceCall) -> Value {
    let args: Vec<Value> = call
        .args
        .iter()
        .map(|a| match a {
            TraceArg::Int(i) => json!(i),
            TraceArg::Str(s) => json!(s),
        })
        .collect();
    json!({"tick": tick, "wt": call.tick, "name": call.name, "entity": call.entity, "args": args})
}

/// The step's calls with its draws placed where they fell (a call's `draw` counts the draws before it).
fn interleaved<'c>(calls: &'c [TraceCall], drawn: &'c [Draw]) -> Vec<Result<&'c TraceCall, &'c Draw>> {
    let mut out = Vec::with_capacity(calls.len() + drawn.len());
    let mut next = calls.iter().peekable();
    for k in 0..=drawn.len() {
        while let Some(call) = next.next_if(|c| c.draw <= k) {
            out.push(Ok(call));
        }
        if let Some(draw) = drawn.get(k) {
            out.push(Err(draw));
        }
    }
    out.extend(next.map(Ok));
    out
}

fn draw_line(tick: i32, draw: &Draw) -> Value {
    let mut line = json!({"tick": tick, "name": "LogicRandom_rand", "entity": -1, "args": [draw.range, draw.result],
                          "caller": draw.caller});
    if let Some((_, libg)) = LIBG_CALLERS.iter().find(|(prefix, _)| draw.caller.starts_with(prefix)) {
        line["libg_caller"] = json!(libg);
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(name: &'static str, draw: usize) -> TraceCall {
        TraceCall { tick: 0, draw, name, entity: 1, args: Vec::new() }
    }

    #[test]
    fn calls_sit_between_the_draws_they_followed() {
        let calls = [call("a", 0), call("b", 1), call("c", 1), call("d", 2)];
        let drawn: Vec<Draw> = (0..2).map(|i| Draw { range: 10, result: i, caller: "X.y:1" }).collect();
        let order: Vec<String> = interleaved(&calls, &drawn)
            .into_iter()
            .map(|i| match i {
                Ok(c) => c.name.to_owned(),
                Err(d) => format!("draw{}", d.result),
            })
            .collect();
        assert_eq!(order, ["a", "draw0", "b", "c", "draw1", "d"]);
    }

    #[test]
    fn window_parses_inclusive_ticks() {
        assert_eq!(TraceWindow::parse("10..20"), Ok((10, 20)));
        assert!(TraceWindow::parse("10-20").is_err());
    }
}
