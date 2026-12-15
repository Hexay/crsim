//! The tables' JSON text: Python's `json.dumps(value, indent=1, ensure_ascii=False)` layout, floats
//! written as Python's `repr`.

use std::fmt::Write;

use crate::value::Value;

/// The value indented by `indent` spaces a level.
pub fn indented(value: &Value, indent: usize) -> String {
    let mut out = String::new();
    write(&mut out, value, indent, 0);
    out
}

fn write(out: &mut String, value: &Value, indent: usize, depth: usize) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Int(n) => {
            let _ = write!(out, "{n}");
        }
        Value::Float(f) => out.push_str(&float_repr(*f)),
        Value::Str(s) => string(out, s),
        Value::Map(m) if m.is_empty() => out.push_str("{}"),
        Value::List(l) if l.is_empty() => out.push_str("[]"),
        Value::Map(m) => {
            out.push('{');
            for (i, (k, v)) in m.iter().enumerate() {
                separator(out, i == 0, indent, depth + 1);
                string(out, k);
                out.push_str(": ");
                write(out, v, indent, depth + 1);
            }
            separator(out, true, indent, depth);
            out.push('}');
        }
        Value::List(l) => {
            out.push('[');
            for (i, v) in l.iter().enumerate() {
                separator(out, i == 0, indent, depth + 1);
                write(out, v, indent, depth + 1);
            }
            separator(out, true, indent, depth);
            out.push(']');
        }
    }
}

fn separator(out: &mut String, first: bool, indent: usize, depth: usize) {
    if !first {
        out.push(',');
    }
    out.push('\n');
    out.extend(std::iter::repeat_n(' ', indent * depth));
}

/// A string with Python's escapes: the quote, the backslash and every control character.
fn string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// The shortest decimal digits that read back as `d` (positive, finite), and the decimal point's
/// place: `d` is `0.<digits> * 10^decpt`.
pub fn shortest_digits(d: f64) -> (String, i32) {
    let text = format!("{d:e}");
    let (mantissa, exponent) = text.split_once('e').expect("LowerExp writes an exponent");
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let exponent: i32 = exponent
        .parse()
        .expect("LowerExp writes a decimal exponent");
    (digits, exponent + 1)
}

/// A float as Python's `repr` writes it, and the specials as `json.dumps` does.
pub fn float_repr(d: f64) -> String {
    if d.is_nan() {
        return "NaN".into();
    }
    if d.is_infinite() {
        return if d > 0.0 {
            "Infinity".into()
        } else {
            "-Infinity".into()
        };
    }
    if d == 0.0 {
        return if d.is_sign_negative() {
            "-0.0".into()
        } else {
            "0.0".into()
        };
    }
    let sign = if d < 0.0 { "-" } else { "" };
    let (digits, decpt) = shortest_digits(d.abs());
    let n = digits.len() as i32;
    let body = if decpt > -4 && decpt <= 16 {
        if decpt <= 0 {
            format!("0.{}{digits}", "0".repeat((-decpt) as usize))
        } else if decpt >= n {
            format!("{digits}{}.0", "0".repeat((decpt - n) as usize))
        } else {
            format!(
                "{}.{}",
                &digits[..decpt as usize],
                &digits[decpt as usize..]
            )
        }
    } else {
        let exponent = decpt - 1;
        let mantissa = if n == 1 {
            digits.clone()
        } else {
            format!("{}.{}", &digits[..1], &digits[1..])
        };
        let sign_e = if exponent < 0 { '-' } else { '+' };
        format!("{mantissa}e{sign_e}{:02}", exponent.abs())
    };
    format!("{sign}{body}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::value::Map;

    #[test]
    fn floats_as_python_repr() {
        for (d, want) in [
            (1.0, "1.0"),
            (0.1, "0.1"),
            (0.1f32 as f64, "0.10000000149011612"),
            (1e16, "1e+16"),
            (1234567890123456.0, "1234567890123456.0"),
            (0.0001, "0.0001"),
            (0.00001, "1e-05"),
            (-2.5e-7, "-2.5e-07"),
            (1.5e300, "1.5e+300"),
            (-0.0, "-0.0"),
        ] {
            assert_eq!(float_repr(d), want, "{d}");
        }
    }

    #[test]
    fn indented_layout() {
        let mut m = Map::new();
        m.insert(
            "a".into(),
            Value::List(vec![Value::Int(1), Value::Str("é\"\u{1}".into())]),
        );
        m.insert("b".into(), Value::Map(Map::new()));
        m.insert("c".into(), Value::List(vec![]));
        let text = indented(&Value::Map(m), 1);
        assert_eq!(
            text,
            "{\n \"a\": [\n  1,\n  \"é\\\"\\u0001\"\n ],\n \"b\": {},\n \"c\": []\n}"
        );
    }
}
