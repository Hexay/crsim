//! The arena: its entity slots and holder, grid, index, the random source, the records, the
//! observer events and the per-tick passes. Every field is here; the methods live in the
//! children (holder_impl.rs, ladder_impl.rs: the trait impls; actions.rs: the action runtime; slots.rs: `Slot` and its accessors).

mod actions;
mod area_kinds;
mod areas;
mod arena;
mod buffs;
mod captures;
mod cards;
mod global_buff;
mod holder_impl;
mod hooks;
mod impacts;
mod ladder_impl;
mod launches;
pub mod mode_spawns;
mod passes;
mod queries;
mod resolvers;
mod roster;
mod scratch;
mod setup;
mod slots;
mod spell_projectiles;
mod spells;
mod towers;
mod units;

pub use scratch::Scratch;
pub use slots::Slot;

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::battle::action::action_context::{ActionContext, ContextRef};
use crate::battle::action::battle_action::ActionTree;
use crate::battle::battle_random::BattleRandom;
use crate::battle::data::action_rows::ActionRows;
use crate::battle::data::battle_records::BattleRecords;
use crate::battle::entity_holder::EntityHolder;
use crate::battle::r#match::ladder_match::LadderMatch;
use crate::battle::projectile::projectile_chain::ProjectileChain;
use crate::battle::projectile::projectile_group::ProjectileGroup;
use crate::battle::target_locks::TargetLocks;
use crate::pathfinding::entity_flags::EntityFlags;
use crate::pathfinding::grid::cell_costs::CellCosts;
use crate::pathfinding::grid::cell_grid::CellGrid;
use crate::pathfinding::grid::tile_map::TileMap;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::index::spatial_index::SpatialIndex;
use crate::pathfinding::r#move::movement_globals::MovementGlobals;

use super::character_spawns::CharacterSpawns;
use super::entity_deaths::EntityDeaths;
use super::hit_queue::HitQueue;
use super::projectile_deflection::ProjectileDeflection;
use super::world_events::WorldEvents;

pub const DEFAULT_SEED: i32 = 1;
pub const RESET_CHARGE_DURING_PUSHBACK: &str =
    "FIX_RESET_CHARGE_DURING_PUSHBACK_WHEN_MOVEMENT_DISABLED";
pub const SKIP_KAMIKAZE_ON_DISCARDED_HIT: &str = "LOGIC_SKIP_KAMIKAZE_ON_DISCARDED_HIT";
pub const HOOK_PULL_SPEED_FLOOR: i32 = 60;
pub const MIN_HOOK_SPEED_FLOOR: i32 = 30;
pub const AREA_EFFECT_BUFF_LIMIT: i32 = 0x10000;
pub const DEATH_SPAWN_IMMUNE_FIRST_TICK: bool = true;
pub const THROWN_DEFAULT_RADIUS: i32 = 1400;
pub const ARROWS: &str = "Arrows";
pub const DEFLECT_ARROWS_AS_WHOLE: bool = false;
/// Membership only.
pub const PARENTLESS_PATHS: &[&str] = &["cast", "placed", "barrage", "chained"];
pub const ROLL_BLOCKING_CELL: i32 = crate::pathfinding::grid::tile_map::NOT_PLACEABLE_BIT;

/// The validator queries (BattleValidatorQueries) and the neighbour query
/// (IndexNeighbourQuery) hold the world or the index, so they are host structs built per
/// call, not fields. `kingElixir`/`kingVisit` are `ladder`.
#[derive(Clone)]
pub struct BattleWorld {
    pub tile_map: &'static TileMap,
    pub holder: EntityHolder,
    pub slots: Vec<Slot>,
    /// Copy-on-write: a movement chain or a fork shares it; the passes write it through
    /// `Arc::make_mut`.
    pub grid: Arc<CellGrid>,
    pub index: SpatialIndex,
    pub costs: CellCosts,
    pub movement_globals: MovementGlobals,
    pub present: Vec<EntityRef>,
    pub arrivals: Vec<EntityRef>,
    pub pre_passes: i32,
    pub views: Vec<EntityRef>,
    pub projectiles: Vec<EntityRef>,
    /// Grid entity to world entity, by identity; lookup only.
    pub known: BTreeMap<EntityRef, EntityRef>,
    pub hits: HitQueue,
    pub spawns: CharacterSpawns,
    pub deaths: EntityDeaths,
    pub deflection: ProjectileDeflection,
    pub hit_counter: i32,
    pub projectile_group_counter: i32,
    pub buff_keys: i32,
    pub random: BattleRandom,
    pub seed: i32,
    pub events: WorldEvents,
    pub champion_views_wanted: bool,
    /// Written while the world is declared, then shared by its clones (forks, reset templates).
    pub variable_keys: Arc<BTreeMap<String, i32>>,
    pub variable_starts: Arc<BTreeMap<i32, i32>>,
    pub game_tag_index: Arc<BTreeMap<String, i32>>,
    pub game_tag_masks: Vec<i64>,
    pub tick: i32,
    pub data_row_ids: Vec<i32>,
    pub data_row_index: BTreeMap<String, i32>,
    pub records: Option<Arc<BattleRecords>>,
    pub global_numbers: BTreeMap<String, i32>,
    pub actions: Option<Arc<ActionRows>>,
    pub skip_kamikaze_on_discarded_hit: bool,
    /// The loaded global, kept beside `movement_globals`.
    pub reset_charge_during_pushback: bool,
    pub flag_bits: &'static EntityFlags,
    /// None until the first collector's step makes them (`locks()`).
    pub locks: Option<TargetLocks>,
    /// Client 17.456: the tick each target claimed by an ActionClaimLocksOnResolvedGameObjects is held to.
    pub claims: BTreeMap<EntityRef, i32>,
    /// The match whose `kingElixir` and `kingVisit` hooks are installed on the world.
    pub ladder: Option<LadderMatch>,
    /// The game mode's spawns (`mode_spawns.rs`), none outside a spawn mode.
    pub mode_spawn: Option<mode_spawns::ModeSpawn>,
    /// The game mode's Augment component (`match::augment`; standard1v1_battle/augment.rs).
    pub augment: Option<crate::battle::r#match::augment::Augment>,
    /// Refuse a play its side's augments don't hold (`augment::slot_of`); off to play as libg does.
    pub augment_plays_checked: bool,
    pub match_ended: bool,
    /// The battle's game mode type is 7, a clan war's: its end rolls for each player (ladder_impl.rs draw_at_end).
    pub clan_war: bool,
    /// The sides in the order a draft's first step re-deals them; empty is side order (ladder_match/draft.rs).
    pub draft_deal_order: Vec<usize>,
    /// The bounds of a pick phase's draws before that re-deal (`ScenarioPlan::draft_draws`).
    pub draft_draws: Vec<i32>,
    pub hits_held: bool,
    pub king_towers: [Option<EntityRef>; 2],
    /// Adopted action trees; an action is `ActionRef { tree, id }` (actions.rs).
    pub trees: Vec<Arc<ActionTree>>,
    /// The `ActionContext` boards, by `ContextRef`.
    pub contexts: Vec<ActionContext>,
    /// The active `ActionContext`.
    pub active_context: Option<ContextRef>,
    pub next_instance_serial: u32,
    /// The shared ProjectileGroup objects, by `ProjectileGroupRef`.
    pub projectile_groups: Vec<ProjectileGroup>,
    /// The shared ProjectileChain objects, by `ProjectileChainRef`.
    pub projectile_chains: Vec<ProjectileChain>,
    pub scratch: Scratch,
    /// Diagnostic: when Some, the pending action rows the spawn-tick skip held back.
    pub spawn_tick_skips: Option<std::collections::BTreeSet<String>>,
}
