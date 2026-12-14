//! ActionRows.Build: the column readers every class builder shares (rates, expressions, id lists,
//! tag masks, filters).

use crsim_tables::JNode;
use crsim_tables::battle::data::game_row::{is_whole, shape};

use super::Build;
use crate::battle::action::functions::IntSupplier;
use crate::battle::data::action_rows::fields::{bool, mistyped_what, text};
use crate::battle::data::failure::{Built, Failure};
use crate::battle::filter::game_object_filter::GameObjectFilter;

impl Build<'_> {
    /// The rate an interval's steps follow, in percent: the hit speed's take on 100, else the
    /// spawn rate, else 100; the hit speed before the spawn speed.
    pub(in super::super) fn interval_rate(&self, f: JNode<'_>) -> Built<IntSupplier> {
        const USUAL_RATE: i32 = 100;
        if bool(f, "AffectedByHitSpeed")? {
            // The binding's hit speed is captured here and applied to USUAL_RATE on each step.
            return Ok(match self.binding.hit_speed() {
                crate::battle::action::functions::IntUnaryOperator::Identity => {
                    IntSupplier::Const(USUAL_RATE)
                }
                crate::battle::action::functions::IntUnaryOperator::HitSpeed(owner) => {
                    IntSupplier::HitSpeedOf(USUAL_RATE, owner)
                }
            });
        }
        Ok(if bool(f, "AffectedBySpawnSpeed")? {
            self.binding.spawn_rate()
        } else {
            IntSupplier::Const(USUAL_RATE)
        })
    }

    /// An expression column: a number is a constant, text is compiled for the entity.
    pub(in super::super) fn expression(&self, value: Option<JNode<'_>>) -> Built<Option<IntSupplier>> {
        let Some(value) = value.filter(|v| !v.is_null()) else {
            return Ok(None);
        };
        if value.is_number() {
            if !is_whole(value) {
                return Err(mistyped_what(&format!(
                    "writes an expression as {} where a whole number is read",
                    shape(value)
                )));
            }
            return Ok(Some(IntSupplier::Const(value.as_int())));
        }
        if !value.is_textual() {
            return Err(mistyped_what(&format!(
                "writes an expression as {} where a text is read",
                shape(value)
            )));
        }
        let text = value.as_text();
        if text.is_empty() {
            return Ok(None);
        }
        self.binding.expression(&text).map(Some)
    }

    /// `expressions(JsonNode)`: None for an unset column; an element may be None.
    pub(in super::super) fn expressions(
        &self,
        values: Option<JNode<'_>>,
    ) -> Built<Option<Vec<Option<IntSupplier>>>> {
        let Some(values) = values.filter(|v| !v.is_null()) else {
            return Ok(None);
        };
        let mut out = Vec::new();
        if values.is_array() {
            for value in values.elements() {
                out.push(self.expression(Some(value))?);
            }
        } else {
            out.push(self.expression(Some(values))?);
        }
        Ok(Some(out))
    }

    /// The global ids of the unit rows a list names, in order; a name with no row is dropped.
    pub(in super::super) fn global_ids(&self, names: Option<JNode<'_>>) -> Built<Vec<i32>> {
        let mut ids = Vec::new();
        let Some(names) = names.filter(|v| !v.is_null()) else {
            return Ok(ids);
        };
        let list: Vec<JNode<'_>> = if names.is_array() {
            names.elements().collect()
        } else {
            vec![names]
        };
        for name in list {
            if let Some(id) = self.records().unit_global_id(&name.as_text())? {
                ids.push(id);
            }
        }
        Ok(ids)
    }

    /// `tags(f, column)`: the column's tag mask, 0 when the row has no such field.
    pub(in super::super) fn tags(&self, f: JNode<'_>, column: &str) -> Built<i64> {
        match f.get(column) {
            Some(v) => self.rows.tag_mask(&v.as_text()),
            None => Ok(0),
        }
    }

    /// A group check's filter, which it must name.
    pub(in super::super) fn object_filter(
        &self,
        name: &str,
        f: JNode<'_>,
    ) -> Built<std::sync::Arc<GameObjectFilter>> {
        let filter = text(f, "ObjectFilter", "")?;
        if filter.is_empty() {
            return Err(Failure::unsupported(format!(
                "{name} checks its group with no filter, which is not modelled"
            )));
        }
        self.records().filter(&filter)
    }
}

/// `first(JsonNode)`: a list's first element, None for an empty one, else the value itself.
pub(in super::super) fn first(value: Option<JNode<'_>>) -> Option<JNode<'_>> {
    match value {
        Some(v) if v.is_array() => v.get_index(0),
        other => other,
    }
}
