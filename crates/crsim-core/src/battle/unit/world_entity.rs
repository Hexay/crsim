//! An entity of the arena: its row, grid view, target view, level, hit points, damage, targeting
//! and selection, buffs, actions and variables.
//! Split: world_entity/*.rs children hold the methods; construct.rs the constructor (`new` is
//! its first part) and the shared build/hit-point helpers.

mod attack;
mod attack_actions;
mod charge;
mod construct;
mod damage;
mod damage_queries;
mod hit_points;
mod hits;
mod layering;
mod level;
mod own_hooks;
mod owner;
mod owner_runs;
mod takes;
mod taunt;
mod typed_hits;

pub use attack::*;
pub use attack_actions::*;
pub use charge::*;
pub use construct::*;
pub use damage::*;
pub use damage_queries::*;
pub use hit_points::*;
pub use hits::*;
pub use layering::*;
pub use level::*;
pub use own_hooks::*;
pub use owner::*;
pub use owner_runs::*;
pub use takes::*;
pub use taunt::*;
pub use typed_hits::*;

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::battle::action::action_holder::ActionHolder;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::battle_entity::{BattleEntity, KIND_CHARACTER};
use crate::battle::projectile::projectile_amounts;
use crate::battle::unit::buff_component::BuffComponent;
use crate::battle::unit::unit_data::UnitData;
use crate::pathfinding::combat::damage_application;
use crate::pathfinding::combat::damage_queries::DamageQueries;
use crate::pathfinding::combat::damage_result::DamageResult;
use crate::pathfinding::combat::hit_points::HitPoints;
use crate::pathfinding::combat::level_scaling;
use crate::pathfinding::combat::packed_level;
use crate::pathfinding::combat::scaling_globals::ScalingGlobals;
use crate::pathfinding::combat::scaling_mode::ScalingMode;
use crate::pathfinding::entity_flags::EntityFlags;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity::GridEntity;
use crate::pathfinding::target::selection_chain::SelectionChain;
use crate::pathfinding::target::target_view::TargetView;
use crate::pathfinding::target::targeting_config::TargetingConfig;
use crate::pathfinding::target::targeting_state::TargetingState;

pub const SIDE_BOTTOM: i32 = 0;
pub const SIDE_TOP: i32 = 1;
pub use crate::battle::spawn::spawn_host::UNMODELLED_CAST_ID;
const NEUTRAL: i32 = 100;
const GATED_SLOT: i32 = 0;
const MAX_PENDING_DURATION_MS: i32 = 1000;
const ALLOW_AOE_ATTACKS_WITHOUT_TARGET: &str = "ALLOW_AOE_ATTACKS_WITHOUT_TARGET";

/// The world is the `w` every free fn takes. For a CharacterEntity, `targeting` and
/// `selection` here are the live copies; see `CharacterEntity::unit`.
#[derive(Clone, Debug)]
pub struct WorldEntity {
    pub base: BattleEntity,
    pub data: Arc<UnitData>,
    pub view: GridEntity,
    pub target_view: TargetView,
    pub packed_level: i32,
    pub hit_points: Option<HitPoints>,
    pub left: bool,
    /// Made lazily by `actionHolder()`; `madeActionHolder()` reads it without making it.
    pub action_holder: Option<ActionHolder>,
    pub cast_id: i32,
    /// Lookup only.
    pub variables: BTreeMap<i32, i32>,
    pub damage: i32,
    pub targeting: TargetingState,
    pub held: Option<EntityRef>,
    pub selection: SelectionChain,
    pub buffs: BuffComponent,
    pub attack_count: i32,
    pub reflected_keys: Vec<i64>,
    pub gate_stunned: bool,
    pub towers_registered: bool,
    /// The pre-pass that last listed the entity (`listedPass`).
    pub listed_pass: i32,
    pub candidates_pass: i32,
    pub capture_watched: bool,
    pub capture_word: i64,
    pub capture_hidden: bool,
    pub tags_watched: bool,
    pub watched_word: i64,
    pub layered: bool,
    pub flying_height_override: i32,
    /// `List<int[]>` of `{delta, floor}`.
    pub height_pushes: Vec<[i32; 2]>,
    pub hit_counter: i32,
    /// Lookup only, filled on first use.
    pub entry_action_rows: BTreeMap<String, ActionRef>,
    pub hit_target_action_row: Option<ActionRef>,
    pub attack_action_row: Option<ActionRef>,
    pub attack_self_action_row: Option<ActionRef>,
}

impl WorldEntity {
    /// The bare constructor: level, hit points, shield and damage. Targeting, selection and target
    /// view are placeholders here; `construct` is the full constructor.
    pub fn new(flag_bits: &'static EntityFlags, data: Arc<UnitData>, mut view: GridEntity, level: i32) -> Self {
        view.flag_bits = flag_bits;
        let packed_level = if data.king {
            packed_level::king(level, &data.rarity)
        } else {
            packed_level::from_level(level, &data.rarity)
        };
        let globals = ScalingGlobals::standard();
        let maximum = level_scaling::hitpoints(
            &globals,
            data.hitpoints,
            packed_level,
            Some(&data.rarity),
            data.king,
            data.summoner_tower,
        );
        // A row without Hitpoints has no hit points, a king's level table aside (Touchdown's DummyKingTower).
        let mut hit_points = (maximum > 0 && data.hitpoints > 0).then(|| HitPoints::new(maximum));
        if let Some(hp) = &mut hit_points {
            hp.decay_step = HitPoints::decay_step(maximum, data.life_time_ms);
            let shield = shield_at(&data, packed_level);
            hp.shield_maximum = shield;
            hp.shield = shield;
        }
        let damage = damage_at(&globals, &data, packed_level);
        let unplaced = EntityRef(u32::MAX);
        let mut entity = WorldEntity {
            base: BattleEntity::new(KIND_CHARACTER),
            data,
            view,
            target_view: TargetView::new(unplaced, None),
            packed_level,
            hit_points,
            left: false,
            action_holder: None,
            cast_id: UNMODELLED_CAST_ID,
            variables: BTreeMap::new(),
            damage,
            targeting: TargetingState::new(unplaced, TargetingConfig::default()),
            held: None,
            selection: SelectionChain::new(0),
            buffs: BuffComponent::default(),
            attack_count: 0,
            reflected_keys: Vec::new(),
            gate_stunned: false,
            towers_registered: false,
            listed_pass: -1,
            candidates_pass: -1,
            capture_watched: false,
            capture_word: 0,
            capture_hidden: false,
            tags_watched: false,
            watched_word: 0,
            layered: false,
            flying_height_override: 0,
            height_pushes: Vec::new(),
            hit_counter: 0,
            entry_action_rows: BTreeMap::new(),
            hit_target_action_row: None,
            attack_action_row: None,
            attack_self_action_row: None,
        };
        entity.refresh_hit_points();
        entity
    }

    pub fn side(&self) -> i32 {
        self.view.side
    }

    pub fn name(&self) -> &str {
        &self.view.name
    }

    pub fn refresh_hit_points(&mut self) {
        self.view.alive = HitPoints::alive_of(self.hit_points.as_ref());
        self.target_view.hit_points = self.hit_points.as_ref().map_or(0, |hp| hp.hit_points);
    }

    pub fn begin_tick(&mut self) {
        self.view.prev_x = self.view.x;
        self.view.prev_y = self.view.y;
        self.view.prev_z = self.view.z;
    }

    /// The bare tag fold; hit_points.rs's `recompute_tags` adds the action holder's and the buffs' tags.
    pub fn recompute_tags(&mut self) {
        self.view.flags = self.view.pending_flags;
        self.view.pending_flags = 0;
    }

    pub fn is_removable(&self) -> bool {
        HitPoints::removable(false, self.hit_points.as_ref())
    }

    pub fn on_registered(&mut self) {
        self.view.id = self.base.id();
    }
}

// Native-derived.
/// A side's team, MaskEntity's rule: neutral is team 2, a player's side its parity (2v2 sides 2
/// and 3 are the partners of 0 and 1). Gotcha: a bare `side & 1` puts neutral 100 on team 0.
pub fn team(side: i32) -> i32 {
    if side == NEUTRAL { 2 } else { side & 1 }
}

/// `takeDrain(damage)` (WorldEntity:3402).
pub fn take_drain(
    entity: &mut WorldEntity,
    damage: i32,
    queries: &mut impl DamageQueries,
) -> DamageResult {
    let Some(hp) = entity.hit_points.as_mut() else {
        return DamageResult::NOTHING;
    };
    let result = damage_application::drain(hp, damage, queries);
    // Gotcha: no shield hit here; `take_drain_in` (takes.rs) is the drain that fires it.
    entity.refresh_hit_points();
    result
}

fn shield_at(row: &UnitData, packed_level: i32) -> i32 {
    if row.shield_hitpoints <= 0 {
        return 0;
    }
    level_scaling::scale(
        &ScalingGlobals::standard(),
        row.shield_hitpoints,
        packed_level,
        ScalingMode::CardHitpoints,
        Some(&row.rarity),
    )
}

fn damage_at(globals: &ScalingGlobals, data: &UnitData, packed: i32) -> i32 {
    let projectile = data.projectile.clone();
    let amount = projectile.map(|p| move || projectile_amounts::damage(globals, &p, packed));
    level_scaling::damage(
        globals,
        data.damage,
        packed,
        Some(&data.rarity),
        data.king,
        data.summoner_tower,
        amount.as_ref().map(|f| f as &dyn Fn() -> i32),
    )
}
