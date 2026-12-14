//! An area effect in the arena: its row, point, life, hit schedule, spawner and actions.
//! Split: area_effect_entity/life.rs, hits.rs (shapes.rs), reach.rs (pull.rs, damage.rs),
//! owner.rs (ActionOwner/SpawnHost; hosts.rs the host classes), gate.rs (the target test and the
//! view hosts). The fields and the records are here.

mod damage;
mod gate;
mod hits;
mod hosts;
mod launch;
mod life;
mod owner;
mod pull;
mod reach;
mod shapes;
mod waiting;

pub use gate::AreaEffectValidatorQueries;
pub use hits::*;
pub use hosts::*;
pub use launch::*;
pub use life::*;
pub use owner::*;
pub use pull::*;
pub use reach::*;
pub use shapes::*;

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::battle::action::action_holder::ActionHolder;
use crate::battle::battle_entity::{BattleEntity, KIND_AREA_EFFECT};
use crate::battle::spawn::spawn_host::UNMODELLED_CAST_ID;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::battle::unit::world_observer::EventValue;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity::GridEntity;
use crate::pathfinding::target::reference_validator::{TYPE_CHARACTER, TYPE_CONTACT};
use crate::pathfinding::target::targeting_config::TargetingConfig;
use crate::pathfinding::target::targeting_state::TargetingState;

use super::area_effect_data::AreaEffectData;

pub const STEP_MS: i32 = 50;
pub const CHARACTER_TYPE_MASK: i32 = 1 << TYPE_CHARACTER;

/// No Default: AreaEffectData and TargetingState have none; the entity is a slot, never taken out.
/// The world is the `w` every free fn takes; the validator queries are
/// `AreaEffectValidatorQueries`, built per query.
#[derive(Clone, Debug)]
pub struct AreaEffectEntity {
    pub base: BattleEntity,
    pub cast_id: i32,
    pub data: Arc<AreaEffectData>,
    pub name: Option<String>,
    pub side: i32,
    pub x: i32,
    pub y: i32,
    pub packed_level: i32,
    pub countdown: i32,
    pub lifetime_override: i32,
    pub spawn_order: Option<Vec<i32>>,
    /// A SpawnHost.
    pub parent: Option<EntityRef>,
    /// A SpawnHost.
    pub follow: Option<EntityRef>,
    pub reached: Vec<i32>,
    pub chained: bool,
    pub struck: Vec<i32>,
    pub action_holder: ActionHolder,
    /// Lookup only.
    pub variables: BTreeMap<i32, i32>,
    pub clone: bool,
    /// The contact view the targeting state owns.
    pub view: GridEntity,
    pub owner: TargetingState,
    pub asking: Option<&'static str>,
    pub follow_offset_x: i32,
    pub follow_offset_y: i32,
}

/// Gotcha: the targeting owner and the holder's owner are the entity's own ref, unknown until the
/// slot is pushed: `new` leaves a placeholder, `construct` pushes the slot and sets both.
#[allow(clippy::too_many_arguments)]
pub fn new(
    w: &BattleWorld,
    data: Arc<AreaEffectData>,
    side: i32,
    x: i32,
    y: i32,
    packed_level: i32,
    parent: Option<EntityRef>,
    follow: Option<EntityRef>,
) -> AreaEffectEntity {
    let unplaced = EntityRef(u32::MAX);
    let view = GridEntity {
        flag_bits: w.flag_bits,
        entity_type: TYPE_CONTACT,
        side,
        x,
        y,
        ..GridEntity::default()
    };
    let countdown = data.life_duration_ms;
    AreaEffectEntity {
        base: BattleEntity::new(KIND_AREA_EFFECT),
        cast_id: UNMODELLED_CAST_ID,
        data,
        name: None,
        side,
        x,
        y,
        packed_level,
        countdown,
        lifetime_override: -1,
        spawn_order: None,
        parent,
        follow,
        reached: Vec::new(),
        chained: false,
        struck: Vec::new(),
        action_holder: ActionHolder::new(Some(unplaced), true),
        variables: BTreeMap::new(),
        clone: false,
        view,
        owner: TargetingState::new(unplaced, TargetingConfig::default()),
        asking: None,
        follow_offset_x: 0,
        follow_offset_y: 0,
    }
}

/// `new AreaEffectEntity(..)` put into its slot: the slot pushed, its own ref set as the
/// targeting owner and the holder's owner. The holder has not been handed it yet.
#[allow(clippy::too_many_arguments)]
pub fn construct(
    w: &mut BattleWorld,
    data: Arc<AreaEffectData>,
    side: i32,
    x: i32,
    y: i32,
    packed_level: i32,
    parent: Option<EntityRef>,
    follow: Option<EntityRef>,
) -> EntityRef {
    let entity = new(w, data, side, x, y, packed_level, parent, follow);
    let me = w.push(Slot::AreaEffect(Box::new(entity)));
    let a = w.aoe_mut(me);
    a.owner.owner = me;
    a.action_holder.owner = Some(me);
    me
}

/// `AreaEffectEntity.Candidate`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub target: EntityRef,
    pub size: i32,
}

/// `AreaEffectEntity.Choice`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Choice {
    pub reach: i32,
    pub candidates: Vec<Candidate>,
    pub refused: Vec<EntityRef>,
    pub struck: Vec<i32>,
    pub chosen: Option<EntityRef>,
}

impl Choice {
    /// As an event argument at depth 2: a Candidate one level further down is its name.
    pub fn value(&self, w: &BattleWorld) -> EventValue {
        let refs = |list: &[EntityRef]| {
            EventValue::List(list.iter().map(|e| EventValue::Ref(w.base_id(*e))).collect())
        };
        EventValue::obj(vec![
            (
                "candidates",
                EventValue::List(
                    self.candidates.iter().map(|_| EventValue::Str("Candidate".to_owned())).collect(),
                ),
            ),
            ("chosen", self.chosen.map_or(EventValue::Null, |e| EventValue::Ref(w.base_id(e)))),
            ("reach", EventValue::int(self.reach)),
            ("refused", refs(&self.refused)),
            ("struck", EventValue::List(self.struck.iter().map(|&i| EventValue::int(i)).collect())),
        ])
    }
}

/// `AreaEffectEntity.Pull`; the accumulators are always five long.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pull {
    pub target: EntityRef,
    pub dx: i32,
    pub dy: i32,
    pub before: [i32; 5],
    pub after: [i32; 5],
}

impl Pull {
    /// One element of areaPulled's list as an event argument at depth 1.
    pub fn value(&self, w: &BattleWorld) -> EventValue {
        let ints = |a: &[i32; 5]| EventValue::List(a.iter().map(|&i| EventValue::int(i)).collect());
        EventValue::obj(vec![
            ("after", ints(&self.after)),
            ("before", ints(&self.before)),
            ("dx", EventValue::int(self.dx)),
            ("dy", EventValue::int(self.dy)),
            ("target", EventValue::Ref(w.base_id(self.target))),
        ])
    }
}
