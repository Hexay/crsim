//! Construction, seeding, variables, data rows, globals, loading
//! and game tags (`binding` is actions.rs).

use std::collections::BTreeMap;
use std::sync::Arc;

use crsim_tables::battle::data::game_tables::GameTables;

use super::{
    BattleWorld, DEFAULT_SEED, RESET_CHARGE_DURING_PUSHBACK, SKIP_KAMIKAZE_ON_DISCARDED_HIT,
};
use crate::battle::battle_random::BattleRandom;
use crate::battle::data::action_rows::ActionRows;
use crate::battle::data::battle_records::BattleRecords;
use crate::battle::data::client_17_456;
use crate::battle::data::failure::{Built, Failure};
use crate::battle::data::game_versions;
use crate::battle::entity_holder::EntityHolder;
use crate::pathfinding::entity_flags::EntityFlags;
use crate::pathfinding::grid::cell_costs::CellCosts;
use crate::pathfinding::grid::cell_grid::CellGrid;
use crate::pathfinding::grid::pathfinding_globals::{
    PATHFINDING_BUILDING_COST, PATHFINDING_DYNAMIC_OCCLUSIONS,
};
use crate::pathfinding::grid::tile_map::TileMap;
use crate::battle::unit::world_entity::thrown;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::index::spatial_index::SpatialIndex;
use crate::pathfinding::r#move::movement_globals::MovementGlobals;

impl BattleWorld {
    pub fn new(tile_map: &'static TileMap) -> Self {
        BattleWorld {
            tile_map,
            holder: EntityHolder::new(),
            slots: Vec::new(),
            grid: Arc::new(CellGrid::new(
                Arc::new(tile_map.clone()),
                PATHFINDING_DYNAMIC_OCCLUSIONS,
                PATHFINDING_BUILDING_COST,
            )),
            index: SpatialIndex::new(tile_map.width(), tile_map.height()),
            costs: CellCosts::standard(),
            movement_globals: MovementGlobals::for_standard_arena(tile_map.width())
                .with_pushback_end_drops_route(true),
            present: Vec::new(),
            arrivals: Vec::new(),
            pre_passes: 0,
            views: Vec::new(),
            projectiles: Vec::new(),
            known: BTreeMap::new(),
            hits: Default::default(),
            spawns: Default::default(),
            deaths: Default::default(),
            deflection: Default::default(),
            hit_counter: 0,
            projectile_group_counter: 0,
            buff_keys: 0,
            random: BattleRandom::new(DEFAULT_SEED),
            seed: DEFAULT_SEED,
            events: Default::default(),
            champion_views_wanted: false,
            variable_keys: Default::default(),
            variable_starts: Default::default(),
            game_tag_index: Default::default(),
            game_tag_masks: Vec::new(),
            tick: 0,
            data_row_ids: Vec::new(),
            data_row_index: BTreeMap::new(),
            records: None,
            global_numbers: BTreeMap::new(),
            actions: None,
            skip_kamikaze_on_discarded_hit: false,
            reset_charge_during_pushback: false,
            flag_bits: &EntityFlags::NONE,
            locks: None,
            claims: BTreeMap::new(),
            ladder: None,
            mode_spawn: None,
            augment: None,
            augment_plays_checked: true,
            match_ended: false,
            clan_war: false,
            draft_deal_order: Vec::new(),
            draft_draws: Vec::new(),
            hits_held: false,
            king_towers: [None, None],
            trees: Vec::new(),
            contexts: Vec::new(),
            active_context: None,
            next_instance_serial: 0,
            projectile_groups: Vec::new(),
            projectile_chains: Vec::new(),
            scratch: super::Scratch::default(),
            spawn_tick_skips: None,
        }
    }

    pub fn seed(&mut self, seed: i32) {
        self.random.reseed(seed);
        self.seed = seed;
    }

    pub fn restore_random(&mut self, state: i32) {
        self.random.reseed(state);
    }

    pub fn register_variable(&mut self, name: &str, key: i32) {
        Arc::make_mut(&mut self.variable_keys).insert(name.to_owned(), key);
    }

    pub fn variable_key(&self, name: &str) -> Option<i32> {
        self.variable_keys.get(name).copied()
    }

    pub fn variable_start(&self, key: i32) -> i32 {
        self.variable_starts.get(&key).copied().unwrap_or(0)
    }

    pub fn data_row(&mut self, name: &str) -> Option<i32> {
        let index = self.data_row_index.get(name).copied();
        let Some(records) = &self.records else {
            return index;
        };
        if index.is_some() {
            return index;
        }
        let global_id = thrown(records.unit_global_id(name))?;
        self.data_row_ids.push(global_id);
        let place = self.data_row_ids.len() as i32 - 1;
        self.data_row_index.insert(name.to_owned(), place);
        Some(place)
    }

    pub fn data_row_id(&self, index: i32) -> i32 {
        self.data_row_ids[index as usize]
    }

    pub fn records(&self) -> &BattleRecords {
        self.records.as_deref().expect("the world is loaded")
    }

    pub fn global_number(&mut self, name: &str) -> i32 {
        if let Some(&number) = self.global_numbers.get(name) {
            return number;
        }
        let number = thrown(self.records().global_number(name));
        self.global_numbers.insert(name.to_owned(), number);
        number
    }

    pub fn protection_cap_percent(&mut self) -> i32 {
        self.global_number("PROTECTION_CAP_PERCENTAGE")
    }

    pub fn load(&mut self, tables: &Arc<GameTables>) -> Built<()> {
        Self::require_modelled(tables)?;
        self.declare(tables)?;
        self.flag_bits = EntityFlags::of(tables);
        let records = Arc::new(BattleRecords::new(tables.clone()));
        self.actions = Some(Arc::new(ActionRows::new(tables.clone(), records.clone())));
        // 17.456 no longer publishes the flag and keeps the fix on.
        let resets = client_17_456::published_flag(&records, RESET_CHARGE_DURING_PUSHBACK)?;
        self.reset_charge_during_pushback = resets.unwrap_or(true);
        self.movement_globals = self
            .movement_globals
            .with_reset_charge_during_pushback_when_movement_disabled(
                self.reset_charge_during_pushback,
            )
            .with_jump_owns_target(client_17_456::plays(tables.version()));
        // 17.456 hardcodes it on.
        self.skip_kamikaze_on_discarded_hit =
            client_17_456::published_flag(&records, SKIP_KAMIKAZE_ON_DISCARDED_HIT)?.unwrap_or(true);
        self.holder.skip_spawn_tick_countdown = client_17_456::plays(tables.version());
        self.holder.late_return = client_17_456::plays(tables.version());
        self.holder.area_damage_judged_at_pulse = client_17_456::plays(tables.version());
        self.holder.buff_level_lowers_after_hold = client_17_456::plays(tables.version());
        self.holder.action_damage_reads_visit_dash = client_17_456::plays(tables.version());
        self.holder.pull_collides_on_start = client_17_456::plays(tables.version());
        self.hits.refuse_kill_after_drain = client_17_456::plays(tables.version());
        self.hits.late_drain = client_17_456::plays(tables.version());
        self.hits.reduces_once_at_entry = client_17_456::plays(tables.version());
        self.hits.kamikaze_kill_deletes_death_spawns = client_17_456::plays(tables.version());
        self.hits.reflect_keys_rider = client_17_456::plays(tables.version());
        self.hits.buff_hit_dodged_at_visit = client_17_456::plays(tables.version());
        self.hits.hidden_buff_reaches_tunnelling = client_17_456::plays(tables.version());
        self.hits.heals_drain_first = client_17_456::plays(tables.version());
        self.hits.buff_heals_queued = client_17_456::plays(tables.version());
        self.hits.damage_gated_at_push = client_17_456::plays(tables.version());
        self.hits.reduction_at_queue =client_17_456::plays(tables.version());
        self.hits.blowdart_poison_sideless = client_17_456::plays(tables.version());
        self.hits.action_hit_percents_at_deal = client_17_456::plays(tables.version());
        self.hits.countered_hit_drops_buff = client_17_456::plays(tables.version());
        self.hits.doom_held_past_drain = client_17_456::plays(tables.version());
        self.deflection.cell_pass_skips_expired = client_17_456::plays(tables.version());
        self.records = Some(records);
        Ok(())
    }

    pub fn require_modelled(tables: &GameTables) -> Built<()> {
        if client_17_456::plays(tables.version()) {
            return Ok(());
        }
        if !game_versions::CLIENT_16_635_1_DATA.contains(&tables.version()) {
            let mut data = game_versions::CLIENT_16_635_1_DATA.to_vec();
            data.sort();
            return Err(Failure::unsupported(format!(
                "the battle models the rules of game client {}, which runs data versions [{}]; it \
                 does not play tables of data version {}",
                game_versions::CLIENT_16_635_1,
                data.join(", "),
                tables.version()
            )));
        }
        Ok(())
    }

    pub fn declare(&mut self, tables: &GameTables) -> Built<()> {
        for row in tables.table("variables")?.rows() {
            for column in row.set_columns() {
                if column != "Name" && column != "DefaultValue" {
                    return Err(Failure::unsupported(format!(
                        "the variables row {} sets {column}, which is not modelled",
                        row.name()
                    )));
                }
            }
            Arc::make_mut(&mut self.variable_keys).insert(row.name().to_owned(), row.index());
            let start = row.int_value("DefaultValue")?;
            if start != 0 {
                Arc::make_mut(&mut self.variable_starts).insert(row.index(), start);
            }
        }
        for row in tables.table("game_tags")?.rows() {
            self.register_game_tag(row.name(), 1i64 << row.index());
        }
        Ok(())
    }

    pub fn declared_variable(&self, name: &str) -> Built<i32> {
        self.variable_keys
            .get(name)
            .copied()
            .ok_or_else(|| Failure::argument(format!("the battle declares no variable {name}")))
    }

    pub fn register_game_tag(&mut self, name: &str, mask: i64) {
        // A name registered twice keeps its index and takes the new mask.
        if let Some(&index) = self.game_tag_index.get(name) {
            self.game_tag_masks[index as usize] = mask;
            return;
        }
        Arc::make_mut(&mut self.game_tag_index).insert(name.to_owned(), self.game_tag_masks.len() as i32);
        self.game_tag_masks.push(mask);
    }

    pub fn game_tag_index(&self, name: &str) -> Option<i32> {
        self.game_tag_index.get(name).copied()
    }

    pub fn passed_over_by_someone(&self, buff: &str) -> bool {
        for &entity in &self.present {
            if self.passes_over(entity, buff) {
                return true;
            }
        }
        for &entity in self.holder.queued() {
            if self.as_we(entity).is_some() && self.passes_over(entity, buff) {
                return true;
            }
        }
        false
    }

    pub fn passes_over(&self, entity: EntityRef, buff: &str) -> bool {
        let data = &self.we(entity).data;
        data.ignore_targets_with_buff.as_deref() == Some(buff) && !data.deprioritize_targets_with_buff
    }

    pub fn game_tag_mask(&self, index: i32) -> i64 {
        self.game_tag_masks[index as usize]
    }
}
