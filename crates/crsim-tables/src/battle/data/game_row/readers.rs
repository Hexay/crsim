//! GameRow's element and field readers and its refusal texts.

use super::{GameRow, is_whole, shape};
use crate::jnode::JNode;
use crate::refusal::Refusal;

impl GameRow {
    pub fn int_element(&self, column: &str, element: JNode<'_>) -> Result<i32, Refusal> {
        if !is_whole(element) {
            return Err(self.mistyped_element(column, element, "a number"));
        }
        Ok(element.as_int())
    }

    pub fn bool_element(&self, column: &str, element: JNode<'_>) -> Result<bool, Refusal> {
        if !element.is_boolean() {
            return Err(self.mistyped_element(column, element, "a boolean"));
        }
        Ok(element.as_boolean())
    }

    pub fn text_element(&self, column: &str, element: JNode<'_>) -> Result<String, Refusal> {
        if !element.is_textual() {
            return Err(self.mistyped_element(column, element, "a text"));
        }
        Ok(element.as_text())
    }

    pub fn table_element<'a>(
        &self,
        column: &str,
        element: JNode<'a>,
    ) -> Result<JNode<'a>, Refusal> {
        if !element.is_object() {
            return Err(self.mistyped_element(column, element, "a table"));
        }
        Ok(element)
    }

    pub fn int_field(
        &self,
        column: &str,
        table: JNode<'_>,
        field: &str,
        fallback: i32,
    ) -> Result<i32, Refusal> {
        let Some(value) = table.get(field).filter(|v| !v.is_null()) else {
            return Ok(fallback);
        };
        if !is_whole(value) {
            return Err(self.mistyped_field(column, field, value, "a number"));
        }
        Ok(value.as_int())
    }

    pub fn bool_field(
        &self,
        column: &str,
        table: JNode<'_>,
        field: &str,
        fallback: bool,
    ) -> Result<bool, Refusal> {
        let Some(value) = table.get(field).filter(|v| !v.is_null()) else {
            return Ok(fallback);
        };
        if !value.is_boolean() {
            return Err(self.mistyped_field(column, field, value, "a boolean"));
        }
        Ok(value.as_boolean())
    }

    pub fn text_field(
        &self,
        column: &str,
        table: JNode<'_>,
        field: &str,
    ) -> Result<String, Refusal> {
        let Some(value) = table.get(field).filter(|v| !v.is_null()) else {
            return Ok(String::new());
        };
        if !value.is_textual() {
            return Err(self.mistyped_field(column, field, value, "a text"));
        }
        Ok(value.as_text())
    }

    pub(super) fn mistyped(&self, column: &str, value: JNode<'_>, expected: &str) -> Refusal {
        Refusal(format!(
            "the {} row {} sets {} to {} where {} is read, which is not modelled",
            self.table,
            self.name,
            column,
            shape(value),
            expected
        ))
    }

    pub(super) fn mistyped_element(
        &self,
        column: &str,
        element: JNode<'_>,
        expected: &str,
    ) -> Refusal {
        Refusal(format!(
            "the {} row {} sets {} to a list holding {} where {} is read, which is not modelled",
            self.table,
            self.name,
            column,
            shape(element),
            expected
        ))
    }

    fn mistyped_field(
        &self,
        column: &str,
        field: &str,
        value: JNode<'_>,
        expected: &str,
    ) -> Refusal {
        Refusal(format!(
            "the {} row {} sets {} to a table whose {} is {} where {} is read, which is not modelled",
            self.table,
            self.name,
            column,
            field,
            shape(value),
            expected
        ))
    }
}
