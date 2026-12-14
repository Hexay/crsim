//! The facade's projectile, area effect, buff, filter, shape and damage type methods.
//! Filters, area effects, buffs and projectiles come from `cache.rs`.

use std::sync::Arc;

use crsim_tables::JNode;

use super::BattleRecords;
use crate::battle::data::client_17_456;
use crate::battle::data::damage_type_row::DamageTypeRow;
use crate::battle::data::failure::Built;
use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::projectile::projectile_data::ProjectileData;
use crate::battle::unit::area_effect_data::AreaEffectData;
use crate::battle::unit::buff_data::BuffData;

impl BattleRecords {
    pub fn filter(&self, name: &str) -> Built<Arc<GameObjectFilter>> {
        self.decoded.filters.get_or_decode(name, || self.filter_records.filter(self.tables(), name))
    }

    /// The damage type a column writes, inline or as the name of a damage types row; None for
    /// none. `written` is the column's node, None for a column left out.
    pub fn damage_type(&self, written: Option<JNode<'_>>) -> Built<Option<Arc<DamageTypeRow>>> {
        Ok(self
            .damage_type_records
            .damage_type(self.tables(), written)?
            .map(Arc::new))
    }

    pub fn circle_radius(&self, name: &str) -> Built<i32> {
        self.area_effect_records.circle_radius(self.tables(), name)
    }

    pub fn circle_checks_origin(&self, name: &str) -> Built<bool> {
        self.area_effect_records.circle_checks_origin(self.tables(), name)
    }

    pub fn area_effect(&self, name: &str) -> Built<Arc<AreaEffectData>> {
        self.decoded.area_effects.get_or_decode(name, || self.area_effect_records.area_effect(self, name))
    }

    pub fn buff(&self, name: &str) -> Built<Arc<BuffData>> {
        self.decoded.buffs.get_or_decode(name, || {
            if self.client_17_456 {
                client_17_456::check_buff(self.tables(), name)?;
            }
            self.buff_records.buff(self.tables(), name)
        })
    }

    pub fn projectile(&self, name: &str) -> Built<Arc<ProjectileData>> {
        self.decoded.projectiles.get_or_decode(name, || self.projectile_records.projectile(self, name))
    }
}
