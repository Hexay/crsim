//! The columns of a card that its placement reads: the units a troop card summons and how many,
//! their formation and stagger, where the card may be placed, and what a spell card casts.

use std::sync::Arc;

use serde::Serialize;

use crate::battle::unit::unit_data::UnitData;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "DeployCard", rename_all = "camelCase")]
pub struct DeployCard {
    pub name: String,
    /// None for a spell.
    pub unit: Option<Arc<UnitData>>,
    pub count: i32,
    pub secondary: Option<Arc<UnitData>>,
    pub secondary_count: i32,
    pub summon_radius: i32,
    pub summon_width: i32,
    pub summon_deploy_delay_ms: i32,
    pub summon_deploy_delay_second_ms: i32,
    pub can_deploy_on_enemy_side: bool,
    pub can_place_on_buildings: bool,
    pub can_place_on_water: bool,
    pub full_lane_deploy: bool,
    pub touchdown_limited_deploy: bool,
    pub deploy_w_tile_margin: i32,
    pub deploy_start_y: i32,
    pub deploy_end_y: i32,
    pub projectile: Option<String>,
    pub area_effect: Option<String>,
    pub search_unit: Option<Arc<UnitData>>,
    pub spell_as_deploy: bool,
    pub radius: i32,
    pub multiple_projectiles: i32,
    pub projectile_waves: i32,
    pub projectile_wave_interval_ms: i32,
    pub projectile_interval_ms: i32,
    pub listed: Vec<DeployCardListed>,
    pub list_offsets_x_mirrored: bool,
    /// Client 17.456 turns a mirrored list by half alone (card_placement::list_offset).
    #[serde(skip)]
    pub list_mirror_by_half_only: bool,
    /// A spell's CustomFirstProjectile, which 17.456 augment spells set (spell_projectiles.rs).
    #[serde(skip)]
    pub custom_first_projectile: Option<String>,
    /// The card an augment spell replaces, whose name the cast's ring test reads (spell_projectiles.rs).
    #[serde(skip)]
    pub base_card: Option<String>,
    pub group: bool,
    pub on_execute_action: Option<String>,
    pub names_character: bool,
}

/// One character of a card's list: its offset from the placed point as
/// the row lists it, and its wait before it deploys.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "DeployCard$Listed", rename_all = "camelCase")]
pub struct DeployCardListed {
    pub unit: Arc<UnitData>,
    pub offset_x: i32,
    pub offset_y: i32,
    pub delay_ms: i32,
}

impl DeployCardListed {
    /// A listed character its card gives no wait of its own.
    pub fn without_delay(unit: Arc<UnitData>, offset_x: i32, offset_y: i32) -> Self {
        DeployCardListed {
            unit,
            offset_x,
            offset_y,
            delay_ms: 0,
        }
    }
}

impl DeployCard {
    /// The card as a play of another form of a deck card places it: this card with the deck
    /// card's staggers.
    pub fn with_stagger_of(&self, deck: &DeployCard) -> DeployCard {
        self.with_staggers(deck.summon_deploy_delay_ms, deck.summon_deploy_delay_second_ms)
    }

    /// The card with the given staggers between the units of its two groups in place of its own.
    pub fn with_staggers(
        &self,
        summon_deploy_delay_ms: i32,
        summon_deploy_delay_second_ms: i32,
    ) -> DeployCard {
        DeployCard {
            summon_deploy_delay_ms,
            summon_deploy_delay_second_ms,
            ..self.clone()
        }
    }

    /// True for a spell card, which summons no unit and casts instead.
    pub fn spell(&self) -> bool {
        self.unit.is_none()
    }

    /// True for a card that casts as it plays: a spell, or a troop card with a projectile.
    pub fn casts(&self) -> bool {
        self.spell() || self.projectile.is_some()
    }

    /// How many units the first group places: its count when the card names its summoned
    /// character, none for a card that only lists its characters.
    pub fn primary_count(&self) -> i32 {
        if self.names_character { self.count } else { 0 }
    }

    /// How many units the second group places: its count when it has a unit, else none.
    pub fn secondary_total(&self) -> i32 {
        if self.secondary.is_none() { 0 } else { self.secondary_count }
    }

    /// The unit of the index-th place of the card: the first group, then the second, then the
    /// list.
    pub fn unit_at(&self, index: i32) -> Option<&Arc<UnitData>> {
        let list_index = index - self.primary_count() - self.secondary_total();
        if list_index >= 0 && (list_index as i64) < self.listed.len() as i64 {
            return Some(&self.listed[list_index as usize].unit);
        }
        if index < self.count || self.secondary.is_none() {
            self.unit.as_ref()
        } else {
            self.secondary.as_ref()
        }
    }

    /// How many units the card places in all; none for a spell.
    pub fn total(&self) -> i32 {
        if self.spell() {
            0
        } else {
            self.primary_count() + self.secondary_total() + self.listed.len() as i32
        }
    }

    /// Whether the card summons a champion: its summoned character, its second group's or one of
    /// its list's.
    pub fn summons_champion(&self) -> bool {
        self.champion().is_some()
    }

    /// The champion the card summons, as a champion's slot finds it: its summoned character, else
    /// its second group's, else the first of its list's that is a champion; None for none.
    pub fn champion(&self) -> Option<&Arc<UnitData>> {
        if let Some(unit) = self.unit.as_ref().filter(|u| u.champion) {
            return Some(unit);
        }
        if let Some(secondary) = self.secondary.as_ref().filter(|u| u.champion) {
            return Some(secondary);
        }
        self.listed
            .iter()
            .map(|entry| &entry.unit)
            .find(|u| u.champion)
    }

    /// The unit the placement is searched for: a spell's search unit, a troop card's own search
    /// unit when it has one, else its summoned unit.
    pub fn placement_unit(&self) -> Option<&Arc<UnitData>> {
        if self.spell() || self.search_unit.is_some() {
            self.search_unit.as_ref()
        } else {
            self.unit.as_ref()
        }
    }
}
