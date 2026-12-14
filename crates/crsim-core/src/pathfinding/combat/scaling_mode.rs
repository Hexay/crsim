//! Which rule scales a stat by level: the rarity table for the two card modes, a percentage per
//! level for the tower modes, nothing for `None`.

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ScalingMode {
    None,
    CardDamage,
    CardHitpoints,
    KingDamage,
    KingHitpoints,
    TowerDamage,
    TowerHitpoints,
}

impl ScalingMode {
    pub fn card(self) -> bool {
        self == ScalingMode::CardDamage || self == ScalingMode::CardHitpoints
    }
}
