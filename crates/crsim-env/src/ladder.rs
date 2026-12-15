//! A Ladder battle between two seats on the battle core, played as players play it.
//! The env writes each decision's observation, masks, rewards and info into the
//! caller's `Out`; it keeps none of them, so a fork is a clone of this and of the caller's buffers.

mod access;
mod checks;
mod decide;
mod fork;
mod give;
mod plays;
pub mod records;
mod reset;
mod template;

pub use checks::check_slot_flags;
pub use reset::ResetArgs;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crsim_core::battle::unit::player_commands::PlayerCommands;
use crsim_core::battle::unit::standard1v1_battle::Standard1v1Battle;
use crsim_core::battle::unit::unit_data::UnitData;
use crsim_core::battle::deploy::mask_entity::MaskEntity;
use crsim_core::pathfinding::grid_entities::EntityRef;
use crsim_tables::battle::data::game_tables::GameTables;

use crate::config::{EnvConfig, SideSetup};
use crate::fault::EnvFault;
use crate::schema::len::ABILITY_SLOTS;
use crate::seat_ids::{KindTable, SeatIds};
use crate::seat_view::{BarRules, Bars};
use crate::vocab::Vocabulary;
use records::{AbilityWaiting, EnemyElixir, Given, SeenPlay, Waiting};

/// What every env of one tables and config shares, read-only.
pub struct Shared {
    pub tables: Arc<GameTables>,
    pub vocabulary: Vocabulary,
    pub config: EnvConfig,
    pub bar_rules: Arc<BarRules>,
}

impl Shared {
    pub fn new(tables: Arc<GameTables>, config: EnvConfig) -> Result<Arc<Self>, String> {
        let config = config.checked()?;
        if let Some(arena) = &config.arena {
            let arenas = crsim_core::battle::replay::scenario_writer::ARENAS;
            let has = tables.table_names().iter().any(|t| t == arenas)
                && tables.table(arenas).map_err(|e| format!("{e:?}"))?.has(arena);
            if !has {
                return Err(format!(
                    "EnvConfig.arena {arena} is no row of the {arenas} table of data version {}",
                    tables.version()
                ));
            }
        }
        let vocabulary = Vocabulary::new(&tables)?;
        let bar_rules = Arc::new(BarRules::new(&tables));
        Ok(Arc::new(Shared { tables, vocabulary, config, bar_rules }))
    }
}

/// The battle and what an episode keeps of it. `Clone` is the deep copy a fork starts from.
#[derive(Clone)]
pub struct LadderEnv {
    pub(crate) shared: Arc<Shared>,
    pub(crate) seed: i32,
    pub(crate) decks: [Vec<String>; 2],
    pub(crate) slots: [Vec<i32>; 2],
    pub(crate) replay_arenas: Option<Vec<Option<String>>>,
    pub(crate) deck_levels: Option<[Vec<i32>; 2]>,
    pub(crate) setups: [Option<SideSetup>; 2],
    pub(crate) replay_setup: bool,
    pub(crate) action_log: Vec<i32>,
    pub(crate) standard: Option<Standard1v1Battle>,
    /// Shared with forks; not episode state.
    pub(crate) template: Option<Arc<template::Template>>,
    pub(crate) commands: PlayerCommands,
    pub(crate) given_cards: HashMap<String, String>,
    pub(crate) given_at: HashMap<String, Given>,
    pub(crate) waiting: Vec<Waiting>,
    pub(crate) enemy_seen: [Vec<String>; 2],
    pub(crate) ability_waiting: Vec<AbilityWaiting>,
    /// Every play placed this episode; the lists below index it.
    pub(crate) seen: Vec<SeenPlay>,
    pub(crate) plays_placed: [Vec<usize>; 2],
    pub(crate) plays_open: [Vec<usize>; 2],
    pub(crate) plays_now: [Vec<usize>; 2],
    pub(crate) placed_count: [i32; 2],
    pub(crate) evolution_seen: [HashMap<String, [i32; 2]>; 2],
    pub(crate) aim_hidden: HashSet<EntityRef>,
    pub(crate) ability_ran: HashMap<i32, i32>,
    pub(crate) elixir_counts: [EnemyElixir; 2],
    pub(crate) bars: Bars,
    pub(crate) evolution_info: HashMap<String, [i32; 2]>,
    pub(crate) plays_tracked: usize,
    pub(crate) ability_uses_counted: usize,
    pub(crate) max_elixir: i32,
    /// Per seat: where its observation numbered `[2]` showed an entity, `[0..2]` in its frame.
    pub(crate) shown: [KindTable<[i32; 3]>; 2],
    pub(crate) seat_ids: SeatIds,
    pub(crate) observation: i32,
    pub(crate) field_seen: [Vec<MaskEntity>; 2],
    pub(crate) landing_seen: [HashMap<String, Arc<Vec<bool>>>; 2],
    pub(crate) ability_units: [[Option<EntityRef>; ABILITY_SLOTS]; 2],
    pub(crate) ability_champions: [[Option<Arc<UnitData>>; ABILITY_SLOTS]; 2],
    pub(crate) ability_indices: [[i32; ABILITY_SLOTS]; 2],
    /// Per seat: its king, left and right princess tower, then the enemy's, left and right as seen.
    pub(crate) towers: [[EntityRef; 6]; 2],
    pub(crate) last_refusal: [i32; 2],
    pub(crate) last_run_refusal: [i32; 2],
    pub(crate) last_ability_run_refusal: [i32; 2],
    pub(crate) illegal_now: [i32; 2],
    pub(crate) illegal_total: [i32; 2],
    pub(crate) not_modelled: i32,
    /// Enemy commands a fork withdrew, counted into new command names so they stay new.
    pub(crate) withdrawn: i32,
    pub(crate) first_side: i32,
    pub(crate) plays_seen: usize,
    pub(crate) ability_uses_seen: usize,
    pub(crate) episode_step: i32,
    pub(crate) done: bool,
    pub(crate) truncated: bool,
    pub(crate) fault: Option<EnvFault>,
}

impl LadderEnv {
    pub fn new(shared: Arc<Shared>) -> Self {
        let bars = Bars::new(shared.bar_rules.clone());
        LadderEnv {
            shared,
            seed: 0,
            decks: Default::default(),
            slots: Default::default(),
            replay_arenas: None,
            deck_levels: None,
            setups: Default::default(),
            replay_setup: false,
            action_log: Vec::new(),
            standard: None,
            template: None,
            commands: PlayerCommands::default(),
            given_cards: HashMap::new(),
            given_at: HashMap::new(),
            waiting: Vec::new(),
            enemy_seen: Default::default(),
            ability_waiting: Vec::new(),
            seen: Vec::new(),
            plays_placed: Default::default(),
            plays_open: Default::default(),
            plays_now: Default::default(),
            placed_count: [0; 2],
            evolution_seen: Default::default(),
            aim_hidden: HashSet::new(),
            ability_ran: HashMap::new(),
            elixir_counts: Default::default(),
            bars,
            evolution_info: HashMap::new(),
            plays_tracked: 0,
            ability_uses_counted: 0,
            max_elixir: 0,
            shown: Default::default(),
            seat_ids: SeatIds::default(),
            observation: 0,
            field_seen: Default::default(),
            landing_seen: Default::default(),
            ability_units: [[None; ABILITY_SLOTS]; 2],
            ability_champions: Default::default(),
            ability_indices: [[-1; ABILITY_SLOTS]; 2],
            towers: [[EntityRef(0); 6]; 2],
            last_refusal: [0; 2],
            last_run_refusal: [0; 2],
            last_ability_run_refusal: [0; 2],
            illegal_now: [0; 2],
            illegal_total: [0; 2],
            not_modelled: 0,
            withdrawn: 0,
            first_side: 0,
            plays_seen: 0,
            ability_uses_seen: 0,
            episode_step: 0,
            done: false,
            truncated: false,
            fault: None,
        }
    }
}
