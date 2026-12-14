//! JNode's value conversions: `as_*` (lenient, with defaults), `*_value` (numbers only) and
//! the can-convert checks.

use super::{JNode, Kind};
use crate::num_parse;

impl<'a> JNode<'a> {
    pub fn as_text(self) -> String {
        match self.kind() {
            Kind::Missing | Kind::Array(_) | Kind::Object(_) => String::new(),
            Kind::Null => "null".into(),
            Kind::Bool(b) => b.to_string(),
            Kind::Int(i) => i.to_string(),
            Kind::Long(l) => l.to_string(),
            Kind::Big(u) => u.to_string(),
            Kind::Double(d) => num_parse::double_to_string(d),
            Kind::Text(s) => s.to_owned(),
        }
    }
    /// The default only for null and missing; a container still answers "".
    pub fn as_text_or(self, default: &str) -> String {
        match self.kind() {
            Kind::Missing | Kind::Null => default.to_owned(),
            _ => self.as_text(),
        }
    }

    pub fn as_int(self) -> i32 {
        self.as_int_or(0)
    }
    pub fn as_int_or(self, default: i32) -> i32 {
        match self.kind() {
            Kind::Text(s) => num_parse::parse_as_int(s, default),
            Kind::Bool(b) => i32::from(b),
            Kind::Int(_) | Kind::Long(_) | Kind::Big(_) | Kind::Double(_) => self.int_value(),
            _ => default,
        }
    }
    pub fn as_long(self) -> i64 {
        self.as_long_or(0)
    }
    pub fn as_long_or(self, default: i64) -> i64 {
        match self.kind() {
            Kind::Text(s) => num_parse::parse_as_long(s, default),
            Kind::Bool(b) => i64::from(b),
            Kind::Int(_) | Kind::Long(_) | Kind::Big(_) | Kind::Double(_) => self.long_value(),
            _ => default,
        }
    }
    pub fn as_double(self) -> f64 {
        self.as_double_or(0.0)
    }
    pub fn as_double_or(self, default: f64) -> f64 {
        match self.kind() {
            Kind::Text(s) => num_parse::parse_as_double(s, default),
            Kind::Bool(b) => f64::from(u8::from(b)),
            Kind::Int(_) | Kind::Long(_) | Kind::Big(_) | Kind::Double(_) => self.double_value(),
            _ => default,
        }
    }
    pub fn as_boolean(self) -> bool {
        self.as_boolean_or(false)
    }
    pub fn as_boolean_or(self, default: bool) -> bool {
        match self.kind() {
            Kind::Bool(b) => b,
            Kind::Int(i) => i != 0,
            Kind::Long(l) => l != 0,
            Kind::Big(u) => u != 0,
            Kind::Text(s) => match num_parse::trim(s) {
                "true" => true,
                "false" => false,
                _ => default,
            },
            _ => default,
        }
    }

    /// A number's value narrowed (integers wrap, a double truncates and saturates); 0 for anything else.
    pub fn int_value(self) -> i32 {
        match self.kind() {
            Kind::Int(i) => i,
            Kind::Long(l) => l as i32,
            Kind::Big(u) => u as i32,
            Kind::Double(d) => d as i32,
            _ => 0,
        }
    }
    pub fn long_value(self) -> i64 {
        match self.kind() {
            Kind::Int(i) => i64::from(i),
            Kind::Long(l) => l,
            Kind::Big(u) => u as i64,
            Kind::Double(d) => d as i64,
            _ => 0,
        }
    }
    pub fn double_value(self) -> f64 {
        match self.kind() {
            Kind::Int(i) => f64::from(i),
            Kind::Long(l) => l as f64,
            Kind::Big(u) => u as f64,
            Kind::Double(d) => d,
            _ => 0.0,
        }
    }
    pub fn boolean_value(self) -> bool {
        matches!(self.kind(), Kind::Bool(true))
    }
    pub fn text_value(self) -> Option<&'a str> {
        match self.kind() {
            Kind::Text(s) => Some(s),
            _ => None,
        }
    }

    pub fn can_convert_to_int(self) -> bool {
        match self.kind() {
            Kind::Int(_) => true,
            Kind::Long(l) => i32::try_from(l).is_ok(),
            Kind::Double(d) => (f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&d),
            _ => false,
        }
    }
    pub fn can_convert_to_long(self) -> bool {
        match self.kind() {
            Kind::Int(_) | Kind::Long(_) => true,
            Kind::Double(d) => (i64::MIN as f64..=i64::MAX as f64).contains(&d),
            _ => false,
        }
    }
}
