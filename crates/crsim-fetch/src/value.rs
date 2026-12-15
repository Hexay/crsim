//! The value tree the game's data files are read into: what a TOML section, a JSON asset or a CSV
//! row's cells hold, and what the tables are written from.

use std::fmt;

use indexmap::IndexMap;
use serde::de::{self, DeserializeSeed, Deserializer, MapAccess, SeqAccess, Visitor};

use crate::pyjson::shortest_digits;

pub type Map = IndexMap<String, Value>;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    List(Vec<Value>),
    Map(Map),
}

impl Value {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_map(&self) -> Option<&Map> {
        match self {
            Value::Map(m) => Some(m),
            _ => None,
        }
    }

    /// Python's truth of a value: null, false, zero and empty are false.
    pub fn truthy(&self) -> bool {
        match self {
            Value::Null => false,
            Value::Bool(b) => *b,
            Value::Int(n) => *n != 0,
            Value::Float(f) => *f != 0.0,
            Value::Str(s) => !s.is_empty(),
            Value::List(l) => !l.is_empty(),
            Value::Map(m) => !m.is_empty(),
        }
    }

    /// The value as a row name: a string as it is, a number in decimal.
    pub fn name_text(&self) -> String {
        match self {
            Value::Null => "null".into(),
            Value::Bool(b) => b.to_string(),
            Value::Int(n) => n.to_string(),
            Value::Float(f) => float_name(*f),
            Value::Str(s) => s.clone(),
            Value::List(_) | Value::Map(_) => format!("{self:?}"),
        }
    }

    pub fn from_toml(v: toml::Value) -> Value {
        match v {
            toml::Value::String(s) => Value::Str(s),
            toml::Value::Integer(n) => Value::Int(n),
            toml::Value::Float(f) => Value::Float(f),
            toml::Value::Boolean(b) => Value::Bool(b),
            toml::Value::Datetime(d) => Value::Str(d.to_string()),
            toml::Value::Array(a) => Value::List(a.into_iter().map(Value::from_toml).collect()),
            toml::Value::Table(t) => Value::Map(
                t.into_iter()
                    .map(|(k, v)| (k, Value::from_toml(v)))
                    .collect(),
            ),
        }
    }
}

/// A float written as a name: shortest digits, a fraction always shown, exponent outside 1e-3..1e7.
fn float_name(f: f64) -> String {
    if !f.is_finite() {
        return if f.is_nan() {
            "NaN".into()
        } else if f > 0.0 {
            "Infinity".into()
        } else {
            "-Infinity".into()
        };
    }
    if f == 0.0 {
        return if f.is_sign_negative() {
            "-0.0".into()
        } else {
            "0.0".into()
        };
    }
    let sign = if f < 0.0 { "-" } else { "" };
    let (digits, decpt) = shortest_digits(f.abs());
    let a = f.abs();
    if (1e-3..1e7).contains(&a) {
        let body = if decpt <= 0 {
            format!("0.{}{digits}", "0".repeat((-decpt) as usize))
        } else if decpt as usize >= digits.len() {
            format!("{digits}{}.0", "0".repeat(decpt as usize - digits.len()))
        } else {
            format!(
                "{}.{}",
                &digits[..decpt as usize],
                &digits[decpt as usize..]
            )
        };
        return format!("{sign}{body}");
    }
    let rest = if digits.len() > 1 { &digits[1..] } else { "0" };
    format!("{sign}{}.{rest}E{}", &digits[..1], decpt - 1)
}

/// A JSON data asset as the client's parser holds it: integers to 64 bits, other numbers as
/// float32. Refuses an escape, a repeated key and a root that is not an object.
pub fn client_json(text: &str) -> Result<Map, String> {
    if text.contains('\\') {
        return Err("a JSON text with an escape, which the decoder does not read".into());
    }
    let mut de = serde_json::Deserializer::from_str(text);
    let root = ClientSeed
        .deserialize(&mut de)
        .and_then(|v| de.end().map(|_| v))
        .map_err(|e| format!("not JSON the decoder reads: {e}"))?;
    match root {
        Value::Map(m) => Ok(m),
        _ => Err("a JSON document whose root is not an object".into()),
    }
}

struct ClientSeed;

impl<'de> DeserializeSeed<'de> for ClientSeed {
    type Value = Value;

    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<Value, D::Error> {
        d.deserialize_any(ClientVisitor)
    }
}

struct ClientVisitor;

impl<'de> Visitor<'de> for ClientVisitor {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a JSON value")
    }

    fn visit_bool<E: de::Error>(self, b: bool) -> Result<Value, E> {
        Ok(Value::Bool(b))
    }

    fn visit_i64<E: de::Error>(self, n: i64) -> Result<Value, E> {
        Ok(Value::Int(n))
    }

    fn visit_u64<E: de::Error>(self, n: u64) -> Result<Value, E> {
        Ok(Value::Int(n as i64))
    }

    fn visit_f64<E: de::Error>(self, f: f64) -> Result<Value, E> {
        Ok(Value::Float(f as f32 as f64))
    }

    fn visit_str<E: de::Error>(self, s: &str) -> Result<Value, E> {
        Ok(Value::Str(s.to_owned()))
    }

    fn visit_unit<E: de::Error>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
        let mut out = Vec::new();
        while let Some(v) = seq.next_element_seed(ClientSeed)? {
            out.push(v);
        }
        Ok(Value::List(out))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
        let mut out = Map::new();
        while let Some(key) = map.next_key::<String>()? {
            let v = map.next_value_seed(ClientSeed)?;
            if out.insert(key.clone(), v).is_some() {
                return Err(de::Error::custom(format!("duplicate field '{key}'")));
            }
        }
        Ok(Value::Map(out))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_json_reads_numbers_as_the_client() {
        let m = client_json(r#"{"a": 1, "b": 0.1, "c": [true, null, "x"]}"#).unwrap();
        assert_eq!(m["a"], Value::Int(1));
        assert_eq!(m["b"], Value::Float(0.1f32 as f64));
        assert_eq!(
            m["c"],
            Value::List(vec![Value::Bool(true), Value::Null, Value::Str("x".into())])
        );
    }

    #[test]
    fn client_json_refuses_what_it_does_not_model() {
        assert!(client_json(r#"{"a": 1, "a": 2}"#).is_err());
        assert!(client_json(r#"{"a": "\n"}"#).is_err());
        assert!(client_json("[1]").is_err());
    }

    #[test]
    fn names_of_numbers() {
        assert_eq!(Value::Int(-3).name_text(), "-3");
        assert_eq!(Value::Float(5.0).name_text(), "5.0");
        assert_eq!(Value::Float(1e10).name_text(), "1.0E10");
        assert_eq!(Value::Float(0.25).name_text(), "0.25");
    }
}
