//! Operator values (`[op, n]`, op one of `= + - * / %`) an inherited row resolves once against its
//! base's value, in 32-bit integers with truncating division.

use super::Resolver;
use super::typing::{csv_int, truncate, wrap32};
use crate::model::Source;
use crate::value::Value;

const OPERATORS: [&str; 6] = ["=", "+", "-", "*", "/", "%"];

fn operator(v: &Value) -> Option<(&str, &Value)> {
    match v {
        Value::List(l) if l.len() == 2 => {
            let op = l[0].as_str().filter(|op| OPERATORS.contains(op))?;
            Some((op, &l[1]))
        }
        _ => None,
    }
}

/// Python's `int()` of an operand: a float truncated, a bool as 0 or 1, a string parsed.
fn as_integer(v: &Value) -> i128 {
    match v {
        Value::Int(n) => *n as i128,
        Value::Float(d) => truncate(*d),
        Value::Bool(b) => *b as i128,
        Value::Str(s) => s.trim().replace('_', "").parse().unwrap_or(0),
        _ => 0,
    }
}

/// The operator value against the base's value, 32-bit, truncated.
pub fn apply_operator(op: &str, operand: &Value, base: i64) -> i64 {
    let base = wrap32(base as i128);
    let n = wrap32(as_integer(operand));
    match op {
        "=" => n,
        "+" => wrap32((base + n) as i128),
        "-" => wrap32((base - n) as i128),
        "*" => wrap32((base * n) as i128),
        "/" if n == 0 => 0,
        "/" => wrap32((base / n) as i128),
        "%" => wrap32((wrap32((base * n) as i128) / 100) as i128),
        _ => unreachable!("not an operator: {op}"),
    }
}

impl Resolver<'_> {
    /// A base value for an operator: read as an integer through the layers; missing is 0.
    fn int_of(&self, stack: &[usize], column: &str) -> i64 {
        let Some(layer) = self.raw_layer(stack, column) else {
            return 0;
        };
        let v = self.stored(layer, column);
        if self.layers[layer].source == Source::Csv {
            let first = match v {
                Value::List(cells) => cells.first().and_then(Value::as_str),
                _ => None,
            };
            return csv_int(first).unwrap_or(0);
        }
        let v = match v {
            Value::List(l) => l.first().unwrap_or(&Value::Int(0)),
            v => v,
        };
        match v {
            Value::Int(n) => wrap32(*n as i128),
            Value::Float(d) => wrap32(truncate(*d)),
            _ => 0,
        }
    }

    pub(super) fn resolve_operators(&mut self, layer: usize, inherited: &[usize]) {
        let mut out = Vec::new();
        for (column, v) in &self.layers[layer].values {
            if let Some((op, operand)) = operator(v) {
                let n = apply_operator(op, operand, self.int_of(inherited, column));
                out.push((column.clone(), n));
            }
        }
        for (column, n) in out {
            self.layers[layer].resolved.insert(column, Value::Int(n));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn operators_in_32_bits() {
        let n = Value::Int;
        assert_eq!(apply_operator("+", &n(5), 10), 15);
        assert_eq!(apply_operator("-", &n(5), 10), 5);
        assert_eq!(apply_operator("*", &n(65536), 65536), 0);
        assert_eq!(apply_operator("/", &n(-2), 7), -3);
        assert_eq!(apply_operator("/", &n(0), 7), 0);
        assert_eq!(apply_operator("%", &n(150), 33), 49);
        assert_eq!(apply_operator("=", &Value::Float(2.9), 1), 2);
        assert_eq!(apply_operator("+", &n(1), i32::MAX as i64), i32::MIN as i64);
        assert!(operator(&Value::List(vec![Value::Str("^".into()), n(1)])).is_none());
    }
}
