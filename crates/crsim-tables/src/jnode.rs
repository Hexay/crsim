//! `JNode`: a borrowed view of a serde_json value as a typed JSON tree node (int, long, big
//! integer, double, text, bool, null, missing, array, object) with lenient conversions. Pinned
//! against recorded answers by `tests/jnode.rs` and `tests/tables.rs`.
//!
//! Gotchas: an integer below `i64::MIN` or above `u64::MAX` reaches serde_json as a double, not a
//! big integer; a literal like `1e400` fails serde_json instead of reading as Infinity; the
//! integer literal `-0` reaches serde_json as the double -0.0, not the int 0. None of these occurs
//! in the 16.635.8 tables.

mod values;

use serde_json::{Map, Value};

/// One node, or the missing node for `None`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JNode<'a>(pub Option<&'a Value>);

/// The node kinds; an integral number takes the narrowest of int, long, big integer.
#[derive(Clone, Copy, Debug)]
pub enum Kind<'a> {
    Missing,
    Null,
    Bool(bool),
    Int(i32),
    Long(i64),
    /// A BigIntegerNode, which serde_json can only hand over up to `u64::MAX`.
    Big(u64),
    Double(f64),
    Text(&'a str),
    Array(&'a [Value]),
    Object(&'a Map<String, Value>),
}

pub const MISSING: JNode<'static> = JNode(None);

impl<'a> JNode<'a> {
    pub fn new(v: &'a Value) -> Self {
        JNode(Some(v))
    }

    pub fn kind(self) -> Kind<'a> {
        match self.0 {
            None => Kind::Missing,
            Some(Value::Null) => Kind::Null,
            Some(Value::Bool(b)) => Kind::Bool(*b),
            Some(Value::Number(n)) => {
                if let Some(l) = n.as_i64() {
                    i32::try_from(l).map_or(Kind::Long(l), Kind::Int)
                } else if let Some(u) = n.as_u64() {
                    Kind::Big(u)
                } else {
                    Kind::Double(n.as_f64().expect("a serde_json number is i64, u64 or f64"))
                }
            }
            Some(Value::String(s)) => Kind::Text(s),
            Some(Value::Array(a)) => Kind::Array(a),
            Some(Value::Object(o)) => Kind::Object(o),
        }
    }

    /// The node's type name.
    pub fn node_type(self) -> &'static str {
        match self.kind() {
            Kind::Missing => "MISSING",
            Kind::Null => "NULL",
            Kind::Bool(_) => "BOOLEAN",
            Kind::Int(_) | Kind::Long(_) | Kind::Big(_) | Kind::Double(_) => "NUMBER",
            Kind::Text(_) => "STRING",
            Kind::Array(_) => "ARRAY",
            Kind::Object(_) => "OBJECT",
        }
    }

    pub fn is_missing_node(self) -> bool {
        self.0.is_none()
    }
    pub fn is_null(self) -> bool {
        matches!(self.0, Some(Value::Null))
    }
    pub fn is_boolean(self) -> bool {
        matches!(self.0, Some(Value::Bool(_)))
    }
    pub fn is_number(self) -> bool {
        matches!(self.0, Some(Value::Number(_)))
    }
    pub fn is_textual(self) -> bool {
        matches!(self.0, Some(Value::String(_)))
    }
    pub fn is_array(self) -> bool {
        matches!(self.0, Some(Value::Array(_)))
    }
    pub fn is_object(self) -> bool {
        matches!(self.0, Some(Value::Object(_)))
    }
    pub fn is_container_node(self) -> bool {
        self.is_array() || self.is_object()
    }
    pub fn is_value_node(self) -> bool {
        !self.is_container_node() && !self.is_missing_node()
    }
    pub fn is_int(self) -> bool {
        matches!(self.kind(), Kind::Int(_))
    }
    pub fn is_long(self) -> bool {
        matches!(self.kind(), Kind::Long(_))
    }
    pub fn is_big_integer(self) -> bool {
        matches!(self.kind(), Kind::Big(_))
    }
    pub fn is_integral_number(self) -> bool {
        matches!(self.kind(), Kind::Int(_) | Kind::Long(_) | Kind::Big(_))
    }
    pub fn is_floating_point_number(self) -> bool {
        matches!(self.kind(), Kind::Double(_))
    }
    pub fn is_double(self) -> bool {
        self.is_floating_point_number()
    }

    /// Children of a container; 0 for every other node.
    pub fn size(self) -> usize {
        match self.kind() {
            Kind::Array(a) => a.len(),
            Kind::Object(o) => o.len(),
            _ => 0,
        }
    }
    /// `size() == 0`, so true for every value node too.
    pub fn is_empty(self) -> bool {
        self.size() == 0
    }

    /// `get(field)`: an object's child, null children included; None for every other node.
    pub fn get(self, field: &str) -> Option<JNode<'a>> {
        match self.kind() {
            Kind::Object(o) => o.get(field).map(JNode::new),
            _ => None,
        }
    }
    pub fn get_index(self, index: usize) -> Option<JNode<'a>> {
        match self.kind() {
            Kind::Array(a) => a.get(index).map(JNode::new),
            _ => None,
        }
    }
    /// `path(field)`: as `get`, MissingNode where `get` answers null.
    pub fn path(self, field: &str) -> JNode<'a> {
        self.get(field).unwrap_or(MISSING)
    }
    pub fn path_index(self, index: usize) -> JNode<'a> {
        self.get_index(index).unwrap_or(MISSING)
    }
    pub fn has(self, field: &str) -> bool {
        self.get(field).is_some()
    }
    pub fn has_index(self, index: usize) -> bool {
        self.get_index(index).is_some()
    }
    pub fn has_non_null(self, field: &str) -> bool {
        self.get(field).is_some_and(|v| !v.is_null())
    }

    /// `fields()`: an object's entries in order; empty for every other node.
    pub fn fields(self) -> impl Iterator<Item = (&'a str, JNode<'a>)> {
        let o = match self.kind() {
            Kind::Object(o) => Some(o),
            _ => None,
        };
        o.into_iter()
            .flatten()
            .map(|(k, v)| (k.as_str(), JNode::new(v)))
    }
    pub fn field_names(self) -> impl Iterator<Item = &'a str> {
        self.fields().map(|(k, _)| k)
    }
    /// `elements()` / `iterator()`: an array's elements or an object's values; empty otherwise.
    pub fn elements(self) -> impl Iterator<Item = JNode<'a>> {
        let (a, o) = match self.kind() {
            Kind::Array(a) => (Some(a), None),
            Kind::Object(o) => (None, Some(o)),
            _ => (None, None),
        };
        let array = a.into_iter().flatten().map(JNode::new);
        array.chain(o.into_iter().flat_map(|o| o.values().map(JNode::new)))
    }
}
