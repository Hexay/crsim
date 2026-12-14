//! What LadderMatch reads and does through the `BattleWorld`: the world answers by handle, and
//! holds the match itself (its `kingElixir` and `kingVisit` hooks reach it there).

use crate::battle::battle::BattleHost;
use crate::battle::data::battle_records::BattleRecords;
use crate::battle::data::failure::Built;
use crate::pathfinding::grid_entities::EntityRef;

use super::LadderMatch;

/// The kind of a live entity, as `clearField` tells them apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClearedKind {
    /// A ProjectileEntity or an AreaEffectEntity.
    Cleared,
    Tower,
    Character,
    /// Any other class, by simple name.
    Other(&'static str),
}

pub trait LadderWorld {
    fn ladder(&self) -> &LadderMatch;

    fn ladder_mut(&mut self) -> &mut LadderMatch;

    fn records(&self) -> &BattleRecords;

    fn live(&self) -> Vec<EntityRef>;

    fn entity_id(&self, entity: EntityRef) -> i32;

    fn is_listed(&self, entity: EntityRef) -> bool;

    fn cleared_kind(&self, entity: EntityRef) -> ClearedKind;

    /// Whether `entity` is a world entity.
    fn is_world_entity(&self, entity: EntityRef) -> bool;

    /// For a TowerEntity: whether it is a king and whether a princess (summoner) tower.
    fn tower_rows(&self, entity: EntityRef) -> Option<(bool, bool)>;

    fn side(&self, entity: EntityRef) -> i32;

    fn name(&self, entity: EntityRef) -> String;

    fn position(&self, entity: EntityRef) -> (i32, i32);

    /// The hit points' current value; `None` for an entity without hit points.
    fn hit_points(&self, entity: EntityRef) -> Option<i32>;

    fn clearing_removal(&mut self, entity: EntityRef);

    fn clearing_kill(&mut self, entity: EntityRef) -> Built<()>;

    fn circle_kill(&mut self, entity: EntityRef, radius: i32);

    fn drain(&mut self, entity: EntityRef, damage: i32);

    fn set_hits_held(&mut self, held: bool);

    fn set_match_ended(&mut self, ended: bool);

    /// Native-derived: the battle-rng draws as the match ends (a clan war's rolls, `BattleWorld::draw_at_end`).
    fn draw_at_end(&mut self) {}

    fn tiebreak_step_end(&mut self);

    /// A battle-random draw in `[0, range)` (`BattleRandom::next`).
    fn draw(&mut self, range: i32, caller: &'static str) -> i32;

    /// Touchdown: a character with a movement component, on or off (a scorer candidate).
    fn moves(&self, _entity: EntityRef) -> bool {
        panic!("a Touchdown match runs on the battle world")
    }

    /// Touchdown's freeze: the character's movement component off.
    fn stop_moving(&mut self, _entity: EntityRef) {
        panic!("a Touchdown match runs on the battle world")
    }

    /// An area effect's remaining life set to -1: it ends on its next tick.
    fn expire_area_effect(&mut self, _entity: EntityRef) {
        panic!("a Touchdown match runs on the battle world")
    }

    fn arena_width(&self) -> i32 {
        panic!("a Touchdown match runs on the battle world")
    }

    fn holder_cleanup(&mut self);
}

/// The battle host that steps a Ladder match: its world, for the tiebreaker's own step.
pub trait LadderHost<C>: BattleHost<C> {
    type World: LadderWorld;

    fn world(&mut self) -> &mut Self::World;
}
