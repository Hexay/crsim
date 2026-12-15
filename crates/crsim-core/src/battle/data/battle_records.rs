//! The battle's records built from the game's own rows: the facade over each table family's
//! reader, split by family: `battle_records/units.rs` (units),
//! `effects.rs` (projectiles, area effects, buffs, filters, shapes, damage types), `cards.rs`
//! (cards and card groups) and `modes.rs` (game modes, timelines, locations, globals). A reader
//! that needs another family's record takes the facade.

mod cache;
mod cards;
mod effects;
mod modes;
mod units;

use std::sync::{Arc, OnceLock};

use crsim_tables::battle::data::game_tables::GameTables;

use super::area_effect_records::AreaEffectRecords;
use super::buff_records::BuffRecords;
use super::card_records::CardRecords;
use super::damage_type_records::DamageTypeRecords;
use super::filter_records::FilterRecords;
use super::projectile_records::ProjectileRecords;
use super::unit_records::UnitRecords;
use super::failure::Built;
use crate::battle::deploy::deploy_card::DeployCard;
use crate::battle::r#match::match_card::MatchCard;
use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::projectile::projectile_data::ProjectileData;
use crate::battle::unit::area_effect_data::AreaEffectData;
use crate::battle::unit::buff_data::BuffData;
use crate::battle::unit::unit_data::UnitData;
use cache::RecordCache;
pub use modes::{
    BEST_OF_DECK_SELECTIONS, BEST_OF_GAME, DRAFT_DECK_SELECTIONS, DraftRules, FIXED_DECK_ORDER, FORCED_CARD_IN_OPENING_HAND, GLOBAL_BUFF, MIRROR_DECK, ModeSpawnRow, PICK_DECK_SELECTION,
    SPAWN_COLUMNS,
};

/// The records the facade hands out from a cache (see `cache.rs`); each is a function of the tables alone.
#[derive(Default)]
struct Decoded {
    filters: RecordCache<GameObjectFilter>,
    area_effects: RecordCache<AreaEffectData>,
    buffs: RecordCache<BuffData>,
    projectiles: RecordCache<ProjectileData>,
    cards: RecordCache<DeployCard>,
    match_cards: RecordCache<MatchCard>,
    card_champions: RecordCache<Option<Arc<UnitData>>>,
    end_screen_delay_ms: OnceLock<Built<i32>>,
    win_conditions: OnceLock<Built<()>>,
}

pub struct BattleRecords {
    tables: Arc<GameTables>,
    /// Whether the tables are of client 17.456 (`client_17_456` gates units, cards, buffs).
    client_17_456: bool,
    decoded: Decoded,
    unit_records: UnitRecords,
    area_effect_records: AreaEffectRecords,
    buff_records: BuffRecords,
    projectile_records: ProjectileRecords,
    filter_records: FilterRecords,
    card_records: CardRecords,
    damage_type_records: DamageTypeRecords,
}

impl BattleRecords {
    pub fn new(tables: Arc<GameTables>) -> Self {
        BattleRecords {
            client_17_456: super::client_17_456::plays(tables.version()),
            tables,
            decoded: Decoded::default(),
            unit_records: UnitRecords::new(),
            area_effect_records: AreaEffectRecords::new(),
            buff_records: BuffRecords::new(),
            projectile_records: ProjectileRecords::new(),
            filter_records: FilterRecords::new(),
            card_records: CardRecords::new(),
            damage_type_records: DamageTypeRecords::new(),
        }
    }

    /// The game tables these records read.
    pub fn tables(&self) -> &GameTables {
        &self.tables
    }

    pub fn tables_arc(&self) -> &Arc<GameTables> {
        &self.tables
    }
}
