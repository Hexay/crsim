//! AreaEffectRecords' shapes: a shaped row's rectangle or circle, and the circle lookups.

use crsim_tables::battle::data::game_row::GameRow;
use crsim_tables::battle::data::game_tables::GameTables;

use super::actions::buff_select;
use super::{AreaEffectRecords, SHAPES};
use crate::battle::data::failure::{Built, Failure};
use crate::battle::unit::area_effect_data::AreaEffectData;

/// A shaped filter form row with its shape read: a circle's radius or a rectangle's width and
/// height. Refused by Shape: another class or none, a circle without a radius, a shape that
/// checks its origin.
pub(super) fn filter_shape(
    tables: &GameTables,
    mut data: AreaEffectData,
    shape: &str,
    unmodelled: &mut Vec<String>,
) -> Built<AreaEffectData> {
    let table = tables.table(SHAPES)?;
    if !table.has(shape) {
        unmodelled.push("Shape".into());
        return Ok(data);
    }
    let row = table.row(shape)?;
    if row.bool("CheckOrigin")? {
        unmodelled.push("Shape".into());
    }
    match row.string("ClassType")?.as_str() {
        "Circle" => {
            if row.int_value("Radius")? < 1 {
                unmodelled.push("Shape".into());
            }
            data.shape_radius = row.int_value("Radius")?;
        }
        "Rectangle" => {
            data.shape_width = row.int_value("Width")?;
            data.shape_height = row.int_value("Height")?;
        }
        _ => unmodelled.push("Shape".into()),
    }
    Ok(data)
}

/// A shaped row with its rectangle read, or its circle (see `circle`). Refused by Shape: another
/// class or none, a rectangle without a filter, or one whose hits would do more than schedule
/// their hit action.
pub(super) fn shaped(
    tables: &GameTables,
    mut data: AreaEffectData,
    shape: &str,
    unmodelled: &mut Vec<String>,
) -> Built<AreaEffectData> {
    let table = tables.table(SHAPES)?;
    if table.has(shape) && table.row(shape)?.string("ClassType")? == "Circle" {
        return circle(tables, data, table.row(shape)?, unmodelled);
    }
    if !table.has(shape) || table.row(shape)?.string("ClassType")? != "Rectangle" {
        unmodelled.push("Shape".into());
        return Ok(data);
    }
    let row = table.row(shape)?;
    if data.filter.is_none()
        || data.damage != 0
        || data.buff.is_some()
        || data.pushback != 0
        || data.projectile.is_some()
        || data.spawn_character.is_some()
        || data.max_radius != 0
        || data.one_hit_per_target
    {
        unmodelled.push("Shape".into());
    }
    data.shape_width = row.int_value("Width")?;
    data.shape_height = row.int_value("Height")?;
    Ok(data)
}

/// A shaped row with its circle read: a filter, a buff select hit action, a typed damage, a push,
/// and nothing else a hit would do; anything else is refused by Shape.
fn circle(
    tables: &GameTables,
    mut data: AreaEffectData,
    row: &GameRow,
    unmodelled: &mut Vec<String>,
) -> Built<AreaEffectData> {
    let buff_select = match &data.on_hit_action {
        Some(action) => buff_select(tables, action)?,
        None => false,
    };
    if data.filter.is_none()
        || (data.damage == 0 && data.pushback < 1 && !buff_select)
        || (data.on_hit_action.is_some() && !buff_select)
        || data.buff.is_some()
        || data.projectile.is_some()
        || data.spawn_character.is_some()
        || data.max_radius != 0
        || data.one_hit_per_target
        || data.shared_damage
    {
        unmodelled.push("Shape".into());
    }
    data.shape_radius = row.int_value("Radius")?;
    Ok(data)
}

impl AreaEffectRecords {
    /// The radius of a shape row that is a circle; any other class, or none, is refused.
    pub fn circle_radius(&self, tables: &GameTables, name: &str) -> Built<i32> {
        let table = tables.table(SHAPES)?;
        if !table.has(name) {
            return Err(Failure::unsupported(format!(
                "the shape {name} is not modelled"
            )));
        }
        let row = table.row(name)?;
        let class = row.string("ClassType")?;
        if class != "Circle" {
            return Err(Failure::unsupported(format!(
                "the shape {name} is a {class}, which is not modelled"
            )));
        }
        Ok(row.int_value("Radius")?)
    }

    /// Whether a circle shape row checks its origin; any other class, or none, is refused.
    pub fn circle_checks_origin(&self, tables: &GameTables, name: &str) -> Built<bool> {
        self.circle_radius(tables, name)?;
        Ok(tables.table(SHAPES)?.row(name)?.bool("CheckOrigin")?)
    }
}
