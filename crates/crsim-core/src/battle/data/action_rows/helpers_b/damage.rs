//! The switch's ActionTakeDamage and ActionDealDamage cases, Build.damageType(JsonNode) and
//! takenDamage.

use crsim_tables::JNode;
use crsim_tables::battle::data::game_row::shape;

use crate::battle::action::action_row::ActionRow;
use crate::battle::action::battle_action::Action;
use crate::battle::action::damage_type::DamageType;
use crate::battle::action::deal_damage::DealDamage;
use crate::battle::action::take_damage::{Damage, NO_TOWER_DAMAGE, TakeDamage};
use crate::battle::data::action_rows::build::Build;
use crate::battle::data::action_rows::fields::{integer, mistyped_what};
use crate::battle::data::damage_type_row::Form;
use crate::battle::data::failure::{Built, Failure};

const DAMAGE_FIELDS: &[&str] = &["BaseDamage", "TowerDamage", "Flags", "Effect"];
const DAMAGE_FLAGS: &[&str] = &[
    "Reflected",
    "NoScaling",
    "NoProtection",
    "NoAmplification",
    "DamagesHidden",
];

impl Build<'_> {
    pub(in super::super) fn take_damage(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        let damage = self.taken_damage(name, f.get("Damage"))?;
        let added = self.expression(f.get("AddedDamage"))?;
        Ok(Action::TakeDamage(TakeDamage::new(shared, damage, added)))
    }

    pub(in super::super) fn deal_damage(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        let _ = name;
        let amount = integer(f, "BaseDamageAmount")?;
        let damage_type = self.damage_type_of(f.get("BaseDamageType"))?;
        Ok(Action::DealDamage(DealDamage::new(
            shared,
            amount,
            damage_type,
        )))
    }

    /// `damageType(JsonNode)`: the damage type a column writes, with the actions it runs on the
    /// hit's source and target; every switch on. A type written inline, an unknown row and a value
    /// of another form are refused.
    pub(in super::super) fn damage_type_of(
        &mut self,
        written: Option<JNode<'_>>,
    ) -> Built<Option<DamageType>> {
        let Some(row) = self.records().damage_type(written)? else {
            return Ok(None);
        };
        let row_name = row.name.clone().unwrap_or_else(|| "null".to_owned());
        if row.form == Form::UnknownRow {
            return Err(mistyped_what(&format!(
                "names the damage type {row_name}, which the damage types table has no row of"
            )));
        }
        if row.form != Form::Named {
            let written = written.expect("a damage type read from a written value");
            return Err(mistyped_what(&format!(
                "names its damage type as {} where a damage types row's name is read",
                shape(written)
            )));
        }
        let mut damage_type = DamageType::builder(row_name);
        damage_type.action_on_source = self.action(row.action_on_source())?;
        damage_type.action_on_target = self.action(row.action_on_target())?;
        Ok(Some(damage_type))
    }

    /// `takenDamage`: a damage-taking row's inline damage. A damage that is not a table, a field
    /// or flag not modelled is refused.
    pub(super) fn taken_damage(&self, name: &str, value: Option<JNode<'_>>) -> Built<Damage> {
        let row = match self.records().damage_type(value)? {
            Some(row) if row.form == Form::Inline => row,
            _ => {
                return Err(Failure::unsupported(format!(
                    "{name} writes its Damage as other than a table, which is not modelled"
                )));
            }
        };
        for field in &row.fields {
            if !DAMAGE_FIELDS.contains(&field.as_str()) {
                return Err(Failure::unsupported(format!(
                    "{name} sets {field} in its Damage, which is not modelled"
                )));
            }
        }
        // Gotcha: the reference flag order is unspecified; with two unmodelled flags its pick may differ.
        let flags = row.flags();
        for flag in &flags {
            if !DAMAGE_FLAGS.contains(&flag.as_str()) {
                return Err(Failure::unsupported(format!(
                    "{name} sets the damage flag {flag}, which is not modelled"
                )));
            }
        }
        Ok(Damage {
            base_damage: row.base_damage()?,
            tower_damage: row.tower_damage(NO_TOWER_DAMAGE)?,
            reflected: flags.contains("Reflected"),
            no_protection: flags.contains("NoProtection"),
            no_amplification: flags.contains("NoAmplification"),
            level_scaled: !flags.contains("NoScaling"),
            damages_hidden: flags.contains("DamagesHidden"),
        })
    }
}
