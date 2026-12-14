//! Anything the holder ticks: a kind, an id from the kind's band, and four component slots with
//! their active bits. The overridable hooks are `BattleEntities` methods on the world, by handle.

use crate::pathfinding::grid_entities::EntityRef;

use super::battle_component::BattleComponents;
use super::entity_actions::EntityActions;
use super::entity_holder::EntityHolder;

pub const COMPONENT_SLOTS: i32 = 4;
pub const UNASSIGNED_ID: i32 = 0;
pub const KIND_AREA_EFFECT: i32 = 3;
pub const KIND_PROJECTILE: i32 = 4;
pub const KIND_CHARACTER: i32 = 5;
pub const IDS_PER_KIND: i32 = 1_000_000;

/// The state `BattleEntity` itself holds; every arena slot embeds one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BattleEntity {
    kind: i32,
    id: i32,
    /// Bit `n` is set while slot `n` holds a component.
    present: i32,
    active_bits: i32,
}

impl BattleEntity {
    pub fn new(kind: i32) -> Self {
        if kind < 0 {
            panic!("an entity's kind is not negative: {kind}");
        }
        BattleEntity { kind, id: UNASSIGNED_ID, present: 0, active_bits: 0 }
    }

    pub fn kind(&self) -> i32 {
        self.kind
    }

    pub fn id(&self) -> i32 {
        self.id
    }

    pub(crate) fn assign_id(&mut self, id: i32) {
        if self.id != UNASSIGNED_ID {
            panic!("entity {} already has its id", self.id);
        }
        self.id = id;
    }

    pub fn attach(&mut self, index: i32) {
        if !(0..COMPONENT_SLOTS).contains(&index) {
            panic!("component index out of range: {index}");
        }
        if self.present & (1 << index) != 0 {
            panic!("component slot {index} is already taken");
        }
        self.present |= 1 << index;
        self.active_bits |= 1 << index;
    }

    /// Frees a slot, leaving its active bit as it was.
    pub fn detach(&mut self, index: i32) {
        if !(0..COMPONENT_SLOTS).contains(&index) {
            panic!("component index out of range: {index}");
        }
        self.present &= !(1 << index);
    }

    /// Whether slot `index` holds a component.
    pub fn has_component(&self, index: i32) -> bool {
        (0..COMPONENT_SLOTS).contains(&index) && self.present & (1 << index) != 0
    }

    pub fn is_active(&self, index: i32) -> bool {
        self.has_component(index) && self.active_bits & (1 << index) != 0
    }

    pub fn set_active(&mut self, index: i32, active: bool) {
        if !self.has_component(index) {
            return;
        }
        if active {
            self.active_bits |= 1 << index;
        } else {
            self.active_bits &= !(1 << index);
        }
    }
}

/// BattleEntity's overridable hooks, as the world answers them for the entity in a slot.
pub trait BattleEntities: BattleComponents + EntityActions {
    fn holder(&self) -> &EntityHolder;

    fn holder_mut(&mut self) -> &mut EntityHolder;

    fn base(&self, entity: EntityRef) -> &BattleEntity;

    fn base_mut(&mut self, entity: EntityRef) -> &mut BattleEntity;

    fn before_registration_visit(&mut self, _entity: EntityRef) {}

    fn on_registered(&mut self, _entity: EntityRef) {}

    /// Whether the fold starts admitted entities in arrival order, not ascending id.
    fn admits_in_arrival_order(&self) -> bool {
        false
    }

    fn released_at_fold(&mut self, _entity: EntityRef) {}

    fn entity_removed(&mut self, _entity: EntityRef, _removed: EntityRef) {}

    fn parent_removed(&mut self, _entity: EntityRef, _removed: EntityRef) {}

    fn pre_hook(&mut self, _entity: EntityRef) {}

    fn add_tag_fold(&mut self, _entity: EntityRef) {}

    fn post_hook(&mut self, _entity: EntityRef) {}

    /// By default the entity's own running actions hear that it leaves.
    fn leaving(&mut self, entity: EntityRef) {
        self.actions_leaving(entity);
    }

    fn is_removable(&mut self, entity: EntityRef) -> bool;
}

/// `registrationVisit()`: the visit of each active component, in slot order, and nothing else.
pub fn registration_visit(w: &mut impl BattleEntities, entity: EntityRef) {
    w.before_registration_visit(entity);
    for slot in 0..COMPONENT_SLOTS {
        if w.base(entity).is_active(slot) {
            w.visit_component(entity, slot);
        }
    }
}
