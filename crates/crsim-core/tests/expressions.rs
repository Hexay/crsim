//! Every distinct string of the 16.635.8 tables and action graph, plus hand-written
//! edges, compiles (folded, unfolded with empty allowed, and with no environment) to the recorded
//! words, depth and evaluation, or to the recorded refusal text (fixture expressions.jsonl.zst).

mod common;

use crsim_core::battle::expression::battle_functions;
use crsim_core::battle::expression::expression::Expression;
use crsim_core::battle::expression::expression_compiler::{compile, compile_with};
use crsim_core::battle::expression::expression_environment::{ExpressionEnvironment, Function};
use crsim_core::battle::expression::expression_evaluator::evaluate;
use crsim_core::battle::expression::expression_error::ExpressionError;
use serde_json::{Value, json};

/// The fixture's census environment: the battle environment's names without a world.
struct Census;

/// The 16.635.8 function table's size; later ids (`is_building`) are client 17.456's.
const CENSUS_FUNCTIONS: i32 = 59;

impl ExpressionEnvironment for Census {
    fn resolve(&self, name: &str) -> Option<Function> {
        if name.eq_ignore_ascii_case("as_int") {
            return Some(Function::new(9000, 1, 2));
        }
        if let Some(e) = battle_functions::by_name(name).filter(|e| e.id < CENSUS_FUNCTIONS) {
            return Some(Function::new(e.id, e.min_arguments, e.max_arguments));
        }
        (name == "self").then_some(Function::new(9001, 0, 0))
    }

    fn constant(&self, name: &str) -> Option<i32> {
        // ActionContext.key: FNV-1a 32 over UTF-8.
        name.strip_prefix('#').map(|key| {
            key.bytes().fold(0x811c_9dc5u32 as i32, |h, b| {
                (h ^ i32::from(b)).wrapping_mul(0x0100_0193)
            })
        })
    }

    fn call(&mut self, id: i32, arguments: &[i32]) -> i32 {
        let mut h = id.wrapping_mul(0x9E37_79B1u32 as i32).wrapping_add(7);
        for a in arguments {
            h = (h ^ a).wrapping_mul(0x0100_0193);
        }
        h
    }
}

fn result(compiled: Result<Expression, ExpressionError>) -> Value {
    match compiled {
        Ok(e) => {
            json!({"code": e.code(), "depth": e.max_depth(), "value": evaluate(&e, &mut Census)})
        }
        Err(ExpressionError(message)) => {
            json!({"error": format!("ExpressionError: {message}")})
        }
    }
}

#[test]
fn table_strings_compile_as_recorded() {
    if common::no_fixtures() {
        return;
    }
    let lines = common::read_lines("expressions.jsonl.zst");
    let mut bad = Vec::new();
    let mut compiled = 0;
    for line in &lines {
        let text = line["text"].as_str().expect("text");
        let got = json!({
            "text": text,
            "folded": result(compile(text, Some(&Census))),
            "plain": result(compile_with(text, Some(&Census), true, false)),
            "bare": result(compile(text, None)),
        });
        if line["folded"].get("code").is_some() {
            compiled += 1;
        }
        if &got != line {
            bad.push(format!("want {line}\ngot  {got}"));
        }
    }
    eprintln!(
        "{} texts, {} compile folded under the census environment",
        lines.len(),
        compiled
    );
    assert!(lines.len() > 10_000 && compiled > 250);
    assert!(
        bad.is_empty(),
        "{} texts differ, first:\n{}",
        bad.len(),
        bad[..bad.len().min(5)].join("\n")
    );
}
