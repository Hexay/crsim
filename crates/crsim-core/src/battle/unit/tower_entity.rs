//! A crown tower: a building that never moves, its targeting and hit-points components, the king's
//! elixir visit and its activation and champion-slot actions.
//! Split: tower_entity/activation.rs holds the activation listener,
//! tower_entity/champions.rs the champion slots and taunt,
//! tower_entity/cooking.rs the cooking host, tower_entity/visits.rs the post-hook and the two
//! components, with their hosts.

mod activation;
mod champions;
mod cooking;
mod visits;

#[cfg(test)]
pub(crate) mod tests;

pub use activation::*;
pub use champions::*;
pub use cooking::*;
pub use visits::*;

use std::sync::Arc;

use crate::battle::action::action_holder::{self, Listener, OWN_DELAY};
use crate::battle::action::battle_action::{ActionId, InTree};
use crate::battle::data::failure::{Built, Failure};
use crate::battle::unit::attack_sequence::AttackSequence;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::battle::unit::unit_data::UnitData;
use crate::battle::unit::world_entity;
use crate::pathfinding::entity_flags::EntityFlags;
use crate::pathfinding::grid::lane_assignment;
use crate::pathfinding::grid::tile_map::TileMap;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::state::resume_helper::StateCalls;
use crate::pathfinding::grid_entity::GridEntity;
use crate::pathfinding::grid_state_setter::GridStateSetter;
use crate::pathfinding::state::state_queries::StateQueries;
use crate::pathfinding::state::state_timers::StateTimers;
use crate::pathfinding::state::state_visit_config::StateVisitConfig;
use crate::pathfinding::target::attack_sequence_entry::AttackSequenceEntry;
use crate::pathfinding::target::targeting_config::TargetingConfig;

use super::world_entity::WorldEntity;

pub const TARGETING_SLOT: i32 = 0;
pub const HIT_POINTS_SLOT: i32 = 2;
/// `BuffComponent.SLOT`, attached by WorldEntity's constructor.
pub const BUFF_SLOT: i32 = 3;
pub const SUMMONER_CHAMPION_ABILITY_ACTION: &str = "SUMMONER_CHAMPION_ABILITY_ACTION";

#[derive(Clone, Debug)]
pub struct TowerEntity {
    pub entity: WorldEntity,
    pub setter: GridStateSetter,
    pub timers: StateTimers,
    pub state_calls: StateCalls,
    pub state_config: StateVisitConfig,
    pub holding_fire: bool,
    /// The serials of the two `Run::ChampionController` runs in
    /// the king's action holder (`championSlot(n)` reads the run by serial).
    pub champion_slots: [Option<u32>; 2],
    pub state_queries: Option<StateQueries>,
    /// Unused: `construct` schedules the row's starting action itself.
    pub starting_action: Option<InTree<ActionId>>,
    /// Unused: `make_champion_slots` builds the row itself.
    pub champion_slot_action: Option<InTree<ActionId>>,
}

impl TowerEntity {
    /// The bare constructor, up to the starting action, on `WorldEntity::new`; `construct` is the full one.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        tile_map: &TileMap,
        flag_bits: &'static EntityFlags,
        data: Arc<UnitData>,
        name: String,
        side: i32,
        x: i32,
        y: i32,
        level: i32,
    ) -> Built<Self> {
        let view = create_view(tile_map, &data, name, side, x, y);
        let mut entity = WorldEntity::new(flag_bits, data, view, level);
        entity.base.attach(BUFF_SLOT);
        assemble(entity, EntityRef(u32::MAX))
    }

    pub fn data(&self) -> &UnitData {
        &self.entity.data
    }

    pub fn side(&self) -> i32 {
        self.entity.side()
    }

    pub fn hold_fire(&mut self) {
        self.holding_fire = true;
        self.entity.base.set_active(TARGETING_SLOT, false);
    }

    pub fn is_inactive(&self) -> bool {
        let view = &self.entity.view;
        (view.flags & view.flag_bits.keeps_targeting_off()) != 0
    }

    pub fn is_removable(&self) -> bool {
        !self.data().king && self.entity.is_removable()
    }

    pub fn state_queries(&mut self) -> StateQueries {
        let side = self.side();
        *self
            .state_queries
            .get_or_insert_with(|| StateQueries::for_unit_with_route(side & 1).with_may_hold_route(false))
    }
}

/// `me` must be the next handle: the tower takes its slot before its starting action is
/// scheduled on its holder, and the handle is returned.
#[allow(clippy::too_many_arguments)]
pub fn construct(
    w: &mut BattleWorld,
    me: EntityRef,
    data: Arc<UnitData>,
    name: String,
    side: i32,
    x: i32,
    y: i32,
    level: i32,
) -> Built<EntityRef> {
    let view = create_view(w.tile_map, &data, name, side, x, y);
    let entity = world_entity::construct(w, me, data.clone(), view, targeting_config(&data), level);
    let tower = assemble(entity, me)?;
    let pushed = w.push(Slot::Tower(Box::new(tower)));
    assert_eq!(pushed, me, "a tower constructed for a handle other than the next");
    if let Some(starting) = &data.on_starting_action {
        start(w, me, starting);
    }
    Ok(me)
}

/// Schedules a starting action on the tower: its own, or its support card's
/// SummonerAction after it (standard1v1_battle/summoner.rs).
pub fn start(w: &mut BattleWorld, me: EntityRef, action: &str) {
    let action = world_entity::build_action(w, me, action);
    if w.we(me).data.king {
        action_holder::holder_mut(w, me).listener = Listener::Activation;
    }
    action_holder::schedule(w, me, action, OWN_DELAY);
}

/// The constructor from its refusals to `refuseAttack` (TowerEntity:137-157).
fn assemble(mut entity: WorldEntity, me: EntityRef) -> Built<TowerEntity> {
    let data = entity.data.clone();
    if !data.unmodelled_columns.is_empty() {
        return Err(Failure::unsupported(format!(
            "{} sets columns the battle does not model: [{}]",
            data.name,
            data.unmodelled_columns.join(", ")
        )));
    }
    if data.starting_buff.is_some() {
        return Err(Failure::unsupported(format!(
            "{} sets a StartingBuff, which a tower is not held to take",
            data.name
        )));
    }
    let setter = GridStateSetter::new(me, -1, None);
    entity.selection.outcome.route_preparer = true;
    entity.base.attach(TARGETING_SLOT);
    entity.base.attach(HIT_POINTS_SLOT);
    refuse_attack(&data)?;
    Ok(TowerEntity {
        entity,
        setter,
        timers: StateTimers::default(),
        state_calls: Vec::new(),
        state_config: StateVisitConfig::for_ground_unit(0),
        holding_fire: false,
        champion_slots: [None, None],
        state_queries: None,
        starting_action: None,
        champion_slot_action: None,
    })
}

fn refuse_attack(data: &UnitData) -> Built<()> {
    let sequence = &data.attack_sequence;
    let mut refused: Option<String> = None;
    if sequence.mode != AttackSequence::MODE_NONE {
        refused = Some(format!(
            "an attack sequence whose mode {} moves the index itself",
            sequence.mode
        ));
    }
    for entry in &sequence.entries {
        let more = entry.variable_damage_time != 0
            || entry.custom_range != -1
            || entry.custom_sight_range != -1
            || entry.custom_minimum_range != -1
            || entry.custom_projectile_start_z != -1
            || entry.custom_projectile_start_radius != -1
            || entry.melee_pushback != 0
            || entry.melee_pushback_all
            || entry.do_attack_action.is_some();
        if more {
            refused =
                Some("an attack sequence entry that sets more than its damage, projectile and pace".into());
        } else if sequence.replaces_attack() && entry.projectile.is_none() && data.has_projectile() {
            refused = Some("an attack sequence entry without a projectile on a tower that fires".into());
        }
    }
    match refused {
        Some(refused) => {
            Err(Failure::unsupported(format!("{} has {refused}, not modelled", data.name)))
        }
        None => Ok(()),
    }
}

fn create_view(tile_map: &TileMap, data: &UnitData, name: String, side: i32, x: i32, y: i32) -> GridEntity {
    GridEntity {
        name,
        side,
        lane: lane_assignment::lane(tile_map, x, y, -1, 0),
        collision_radius: data.collision_radius,
        mass: data.mass,
        building: true,
        occludes: true,
        movement_component: false,
        movement_active: false,
        crown_tower: data.king || data.summoner_tower,
        king_candidate: if data.king { 1 } else { 0 },
        targetable: 1,
        x,
        y,
        ..GridEntity::default()
    }
}

pub fn targeting_config(data: &UnitData) -> TargetingConfig {
    let sequence = &data.attack_sequence;
    TargetingConfig {
        has_projectile: data.has_projectile(),
        sight_clip: data.sight_clip,
        sight_clip_side: data.sight_clip_side,
        keep_target_with_pending_damage: data.keep_target_with_pending_damage,
        attack_sequence_mode: sequence.mode,
        attack_sequence_length: sequence.order.len() as i32,
        attack_sequence_step_ids: Some(sequence.order.as_slice().into()),
        attack_sequence_entries: Some(sequence_entries(sequence).into()),
        ..TargetingConfig::tower(
            &data.name,
            data.range,
            data.sight_range,
            data.collision_radius,
            data.hit_speed_ms,
            data.load_time_ms,
            data.summoner_tower,
        )
    }
}

pub fn sequence_entries(sequence: &AttackSequence) -> Vec<AttackSequenceEntry> {
    if sequence.entries.is_empty() {
        return vec![AttackSequenceEntry::none()];
    }
    let mut steps = Vec::new();
    for entry in &sequence.entries {
        steps.push(AttackSequenceEntry::new(
            AttackSequenceEntry::NO_OVERRIDE,
            AttackSequenceEntry::NO_OVERRIDE,
            AttackSequenceEntry::NO_OVERRIDE,
            entry.hit_speed_multiplier,
        ));
    }
    steps
}
