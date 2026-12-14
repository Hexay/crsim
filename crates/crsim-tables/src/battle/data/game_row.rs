//! One row of a game table. The element/field readers and the refusal texts are in
//! `game_row/readers.rs`.

mod readers;

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use serde_json::{Map, Value};

use crate::jnode::JNode;
use crate::refusal::Refusal;

pub struct GameRow {
    /// The table the row is of, for the messages that name it.
    table: String,
    name: String,
    index: i32,
    class_name: Option<String>,
    columns: Arc<Map<String, Value>>,
    global_id: Option<i32>,
    /// The columns read through this view, or None for a view that does not track them.
    read: Option<Mutex<BTreeSet<String>>>,
}

impl GameRow {
    pub fn new(
        table: &str,
        name: &str,
        index: i32,
        class_name: Option<&str>,
        columns: Map<String, Value>,
        global_id: Option<i32>,
    ) -> Self {
        GameRow {
            table: table.to_owned(),
            name: name.to_owned(),
            index,
            class_name: class_name.map(str::to_owned),
            columns: Arc::new(columns),
            global_id,
            read: None,
        }
    }

    pub fn tracking(&self) -> GameRow {
        GameRow {
            table: self.table.clone(),
            name: self.name.clone(),
            index: self.index,
            class_name: self.class_name.clone(),
            columns: Arc::clone(&self.columns),
            global_id: self.global_id,
            read: Some(Mutex::new(BTreeSet::new())),
        }
    }

    /// The columns read through this view so far. Panics for a view that does not track them.
    pub fn read(&self) -> BTreeSet<String> {
        match &self.read {
            Some(read) => read.lock().expect("read set poisoned").clone(),
            None => panic!("the row {} does not track its reads", self.name),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn index(&self) -> i32 {
        super::read_audit::record(&self.table, super::read_audit::INDEX);
        self.index
    }

    /// Panics for a row whose table carries no global id.
    pub fn global_id(&self) -> i32 {
        match self.global_id {
            Some(id) => id,
            None => panic!("the row {} carries no global id", self.name),
        }
    }

    pub fn global_id_opt(&self) -> Option<i32> {
        self.global_id
    }

    pub fn class_name(&self) -> Option<&str> {
        self.class_name.as_deref()
    }

    pub fn columns(&self) -> &Map<String, Value> {
        &self.columns
    }

    /// The columns set to something other than an empty cell, false, 0, an empty list or table.
    pub fn set_columns(&self) -> Vec<String> {
        let mut out = Vec::new();
        for (key, value) in self.columns.iter() {
            let v = JNode::new(value);
            let set = !v.is_null()
                && !(v.is_textual() && v.as_text().is_empty())
                && !(v.is_boolean() && !v.as_boolean())
                && !(v.is_number() && v.as_double() == 0.0)
                && !(v.is_container_node() && v.is_empty());
            if set {
                out.push(key.clone());
            }
        }
        out
    }

    pub fn has(&self, column: &str) -> bool {
        super::read_audit::record(&self.table, column);
        if let Some(read) = &self.read {
            read.lock()
                .expect("read set poisoned")
                .insert(column.to_owned());
        }
        self.columns.get(column).is_some_and(|v| !v.is_null())
    }

    /// The column's raw value, or None when the row does not set it.
    pub fn value(&self, column: &str) -> Option<JNode<'_>> {
        if self.has(column) {
            self.columns.get(column).map(JNode::new)
        } else {
            None
        }
    }

    pub fn int_value(&self, column: &str) -> Result<i32, Refusal> {
        let Some(value) = self.set(column) else {
            return Ok(0);
        };
        if !is_whole(value) {
            return Err(self.mistyped(column, value, "a number"));
        }
        Ok(value.as_int())
    }

    pub fn bool(&self, column: &str) -> Result<bool, Refusal> {
        let Some(value) = self.set(column) else {
            return Ok(false);
        };
        if !value.is_boolean() {
            return Err(self.mistyped(column, value, "a boolean"));
        }
        Ok(value.as_boolean())
    }

    pub fn string(&self, column: &str) -> Result<String, Refusal> {
        let Some(value) = self.set(column) else {
            return Ok(String::new());
        };
        if !value.is_textual() {
            return Err(self.mistyped(column, value, "a text"));
        }
        Ok(value.as_text())
    }

    pub fn strings(&self, column: &str) -> Result<Vec<String>, Refusal> {
        let mut out = Vec::new();
        if let Some(value) = self.set(column) {
            if !value.is_array() {
                return Err(self.mistyped(column, value, "a list of texts"));
            }
            for element in value.elements() {
                if !element.is_textual() {
                    return Err(self.mistyped_element(column, element, "a list of texts"));
                }
                out.push(element.as_text());
            }
        }
        Ok(out)
    }

    pub fn ints(&self, column: &str) -> Result<Vec<i32>, Refusal> {
        let mut out = Vec::new();
        if let Some(value) = self.set(column) {
            if !value.is_array() {
                return Err(self.mistyped(column, value, "a list of numbers"));
            }
            for element in value.elements() {
                if !is_whole(element) {
                    return Err(self.mistyped_element(column, element, "a list of numbers"));
                }
                out.push(element.as_int());
            }
        }
        Ok(out)
    }

    /// The column's value when set to anything but an empty cell, recording the read.
    fn set(&self, column: &str) -> Option<JNode<'_>> {
        self.value(column)
            .filter(|v| !(v.is_textual() && v.as_text().is_empty()))
    }
}

impl std::fmt::Display for GameRow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.name)
    }
}

/// A whole number an int holds: an integer, or a fraction with nothing after its point.
pub fn is_whole(value: JNode<'_>) -> bool {
    value.is_number()
        && value.can_convert_to_int()
        && (value.is_integral_number() || value.as_double() == value.as_double().round_ties_even())
}

/// A value's shape as a refusal names it: its kind, with its keys or its value.
pub fn shape(value: JNode<'_>) -> String {
    if value.is_object() {
        let keys: Vec<&str> = value.field_names().collect();
        return if keys.is_empty() {
            "an empty table".into()
        } else {
            format!("a table of {}", keys.join(", "))
        };
    }
    if value.is_array() {
        return format!("a list of {}", value.size());
    }
    if value.is_textual() {
        return format!("the text \"{}\"", value.as_text());
    }
    if value.is_boolean() {
        return format!("the boolean {}", value.as_boolean());
    }
    if value.is_integral_number() {
        return format!("the number {}", value.as_text());
    }
    if value.is_number() {
        return format!("the fraction {}", value.as_text());
    }
    format!("a {}", value.node_type().to_lowercase())
}
