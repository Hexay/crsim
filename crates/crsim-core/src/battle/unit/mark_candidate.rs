//! One candidate a mark action may land on (`SetIndicatorOnTarget.Candidate`): an entity read
//! through the world, refusing the hit-point reads of one without hit points.

use crate::battle::action::action_holder;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

/// `SetIndicatorOnTarget::Candidate` is this type; its `candidate_*` fns forward to the methods.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MarkCandidate {
    pub entity: EntityRef,
    pub action: String,
}

impl MarkCandidate {
    pub fn new(entity: EntityRef, action: String) -> Self {
        MarkCandidate { entity, action }
    }

    pub fn id(&self, w: &BattleWorld) -> i32 {
        w.we(self.entity).base.id()
    }

    pub fn row_name(&self, w: &BattleWorld) -> String {
        w.we(self.entity).data.name.clone()
    }

    pub fn max_hit_points(&self, w: &BattleWorld) -> i32 {
        let Some(hit_points) = &w.we(self.entity).hit_points else {
            crate::refuse!(
                "{} compares the maximum hit points of {}, which has none",
                self.action,
                self.row_name(w)
            );
        };
        hit_points.maximum + hit_points.shield_maximum
    }

    pub fn current_hit_points(&self, w: &BattleWorld) -> i32 {
        let Some(hit_points) = &w.we(self.entity).hit_points else {
            crate::refuse!(
                "{} compares the current hit points of {}, which has none",
                self.action,
                self.row_name(w)
            );
        };
        hit_points.hit_points + hit_points.shield
    }

    pub fn x(&self, w: &BattleWorld) -> i32 {
        w.we(self.entity).view.x
    }

    pub fn y(&self, w: &BattleWorld) -> i32 {
        w.we(self.entity).view.y
    }

    /// The holder is the entity's (lazily made, so `&mut`).
    pub fn holder(&self, w: &mut BattleWorld) -> EntityRef {
        action_holder::holder_mut(w, self.entity);
        self.entity
    }
}
