//! How a reader types a value: CSV cells by the column's declared type, TOML values by kind.

use crate::schema::is_digits;
use crate::value::Value;

/// An empty int cell, and the TOML int 2147483647: the reader's default, read as absent.
const INT_DEFAULT: i64 = 0x7fff_ffff;

pub fn wrap32(n: i128) -> i64 {
    n as i32 as i64
}

pub fn truncate(d: f64) -> i128 {
    d.trunc() as i128
}

pub fn is_list(declared: Option<&str>) -> bool {
    declared.is_some_and(|d| d.to_lowercase().ends_with("array"))
}

/// int, bool, string, float or None, from a CSV type (`int`, `Int`, `StringArray`, ...).
pub fn base_kind(declared: Option<&str>) -> Option<&'static str> {
    let t = declared.unwrap_or_default().to_lowercase();
    match t.strip_suffix("array").unwrap_or(&t) {
        "int" => Some("int"),
        "boolean" | "bool" => Some("bool"),
        "string" => Some("string"),
        "float" => Some("float"),
        _ => None,
    }
}

/// A CSV int cell: up to 11 characters, an optional '-', digits only, else 0; 32-bit. Empty, or
/// the default value: None.
pub fn csv_int(text: Option<&str>) -> Option<i64> {
    let text = text.filter(|t| !t.is_empty())?;
    let body = text.strip_prefix('-').unwrap_or(text);
    if text.encode_utf16().count() > 11 || !is_digits(body) {
        return Some(0);
    }
    let n = wrap32(text.parse::<i128>().unwrap_or(0));
    (n != INT_DEFAULT).then_some(n)
}

/// `float(text)` as Python reads it, or None where Python refuses the text.
fn python_float(text: &str) -> Option<f64> {
    let t = text.trim();
    let unsigned = t.strip_prefix(['+', '-']).unwrap_or(t);
    let lower = unsigned.to_ascii_lowercase();
    let negative = t.starts_with('-');
    if lower == "inf" || lower == "infinity" {
        return Some(if negative {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        });
    }
    if lower == "nan" {
        return Some(f64::NAN);
    }
    let (mantissa, exponent) = match lower.split_once('e') {
        Some((m, e)) => (m, Some(e.strip_prefix(['+', '-']).unwrap_or(e))),
        None => (lower.as_str(), None),
    };
    let (int, frac) = mantissa
        .split_once('.')
        .map_or((mantissa, None), |(i, f)| (i, Some(f)));
    let ok = match frac {
        None => digit_part(int),
        Some(f) if int.is_empty() => digit_part(f),
        Some(f) => digit_part(int) && (f.is_empty() || digit_part(f)),
    } && exponent.is_none_or(digit_part);
    ok.then(|| t.replace('_', "").parse().ok()).flatten()
}

/// Digits with single underscores between them.
fn digit_part(s: &str) -> bool {
    !s.is_empty()
        && !s.starts_with('_')
        && !s.ends_with('_')
        && !s.contains("__")
        && s.chars().all(|c| c.is_ascii_digit() || c == '_')
}

fn csv_cell(kind: Option<&str>, text: Option<&str>) -> Value {
    match kind {
        Some("int") => csv_int(text).map_or(Value::Null, Value::Int),
        Some("bool") => Value::Bool(text.unwrap_or_default().to_lowercase() == "true"),
        Some("float") => match text.filter(|t| !t.is_empty()).and_then(python_float) {
            Some(d) => Value::Float(d as f32 as f64),
            None => Value::Float(0.0),
        },
        _ => Value::Str(text.unwrap_or_default().to_owned()),
    }
}

/// A CSV column's cells as read: the first cell, or for a list every cell up to the last set one.
pub fn csv_value(declared: Option<&str>, cells: &Value) -> Value {
    let cells: Vec<Option<&str>> = match cells {
        Value::List(l) => l.iter().map(Value::as_str).collect(),
        _ => Vec::new(),
    };
    let kind = base_kind(declared);
    if !is_list(declared) {
        return csv_cell(kind, cells.first().copied().unwrap_or(Some("")));
    }
    let empty_tail = cells
        .iter()
        .rev()
        .take_while(|c| c.is_none_or(str::is_empty))
        .count();
    let out = cells[..cells.len() - empty_tail]
        .iter()
        .map(|c| match kind {
            Some("int") if c.is_none_or(str::is_empty) => Value::Int(0),
            Some("int") => Value::Int(csv_int(*c).unwrap_or(INT_DEFAULT)),
            _ => csv_cell(kind, Some(c.unwrap_or_default())),
        });
    Value::List(out.collect())
}

/// A TOML value as a reader of this kind gets it: 32-bit ints, a list column written as a scalar
/// reads empty, an int reader truncates a float. A value that does not fit the kind is kept.
pub fn toml_value(kind: Option<&str>, list: bool, v: &Value) -> Value {
    match v {
        Value::List(l) => Value::List(l.iter().map(|x| toml_value(kind, false, x)).collect()),
        _ if list => Value::List(Vec::new()),
        Value::Int(n) => {
            let n = wrap32(*n as i128);
            match kind {
                Some("float") => Value::Float(n as f32 as f64),
                Some("int") if n == INT_DEFAULT => Value::Null,
                _ => Value::Int(n),
            }
        }
        Value::Float(d) if kind == Some("int") => Value::Int(wrap32(truncate(*d))),
        v => v.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_ints() {
        assert_eq!(csv_int(Some("12")), Some(12));
        assert_eq!(csv_int(Some("-12")), Some(-12));
        assert_eq!(csv_int(Some("2147483647")), None);
        assert_eq!(csv_int(Some("4294967296")), Some(0));
        assert_eq!(csv_int(Some("1.5")), Some(0));
        assert_eq!(csv_int(Some("123456789012")), Some(0));
        assert_eq!(csv_int(Some("")), None);
    }

    #[test]
    fn python_floats() {
        assert_eq!(python_float(" 1_000.5 "), Some(1000.5));
        assert_eq!(python_float(".5"), Some(0.5));
        assert_eq!(python_float("5."), Some(5.0));
        assert_eq!(python_float("1e3"), Some(1000.0));
        assert_eq!(python_float("-Infinity"), Some(f64::NEG_INFINITY));
        assert_eq!(python_float("1__0"), None);
        assert_eq!(python_float("abc"), None);
        assert_eq!(python_float("."), None);
    }

    #[test]
    fn csv_lists_drop_trailing_empties() {
        let s = |t: &str| Value::Str(t.into());
        let cells = Value::List(vec![s("1"), s(""), s("3"), Value::Null]);
        let ints = Value::List(vec![Value::Int(1), Value::Int(0), Value::Int(3)]);
        assert_eq!(csv_value(Some("IntArray"), &cells), ints);
        assert_eq!(csv_value(Some("int"), &cells), Value::Int(1));
        let truthy = Value::List(vec![s("TRUE")]);
        assert_eq!(csv_value(Some("Boolean"), &truthy), Value::Bool(true));
    }

    #[test]
    fn toml_values_by_kind() {
        assert_eq!(
            toml_value(Some("float"), false, &Value::Int(2)),
            Value::Float(2.0)
        );
        assert_eq!(
            toml_value(Some("int"), false, &Value::Float(-2.7)),
            Value::Int(-2)
        );
        assert_eq!(
            toml_value(Some("int"), false, &Value::Int(INT_DEFAULT)),
            Value::Null
        );
        assert_eq!(toml_value(None, true, &Value::Int(1)), Value::List(vec![]));
        assert_eq!(toml_value(None, false, &Value::Int(1 << 32)), Value::Int(0));
    }
}
