//! The damage a filter form area effect deals to each object it reaches.

use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "$class", rename = "AreaDamageType", rename_all = "camelCase")]
pub struct AreaDamageType {
    pub name: Option<String>,
    pub base_damage: i32,
    pub tower_damage: i32,
    /// 17.456's BuildingDamage; NO_TOWER_DAMAGE when the type has none (16.635 has no such field).
    #[serde(skip_serializing_if = "AreaDamageType::unset")]
    pub building_damage: i32,
}

impl AreaDamageType {
    /// The tower or building amount a type that gives none has.
    pub const NO_TOWER_DAMAGE: i32 = -1;

    fn unset(amount: &i32) -> bool {
        *amount == Self::NO_TOWER_DAMAGE
    }

    /// libg DamageType_amount (0x10e73fc): a crown tower's TowerDamage, else a building's BuildingDamage,
    /// else BaseDamage; a negative one falls through.
    pub fn amount(&self, crown_tower: bool, building: bool) -> i32 {
        if crown_tower && self.tower_damage >= 0 {
            self.tower_damage
        } else if building && self.building_damage >= 0 {
            self.building_damage
        } else {
            self.base_damage
        }
    }
}
