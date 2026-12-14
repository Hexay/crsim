//! What applying a hit needs from outside the targeting component: the damages at the owner's
//! level, the battle's hit ids and where damage goes. The implementor is also the arena.

use super::target_view::TargetViews;
use super::targeting_state::TargetingState;
use crate::pathfinding::grid_entities::EntityRef;

pub const NO_CHARGE: i32 = -1;

pub const CHARGE_COMPLETE: i32 = 10000;

pub trait HitQueries: TargetViews {
    fn damage(&self) -> i32;

    fn special_damage(&self) -> i32 {
        self.damage()
    }

    fn charge_progress(&self) -> i32 {
        NO_CHARGE
    }

    fn charged_damage(&self) -> i32 {
        self.damage()
    }

    fn reset_charge(&mut self) {}

    fn hit_allowed(&mut self) {}

    fn attack_counted(&mut self) {}

    fn step_pushback(&mut self, _target: Option<EntityRef>) {}

    fn direct_hit_dealt(&mut self) {}

    fn owner_movement_on(&self) -> bool {
        false
    }

    fn attack_recoil(&mut self, _x: i32, _y: i32) {}

    fn attack_forbidden(&self) -> bool {
        false
    }

    fn next_hit_id(&mut self) -> i32 {
        0
    }

    fn deal_damage(
        &mut self,
        target: EntityRef,
        damage: i32,
        hit_id: i32,
        direction_x: i32,
        direction_y: i32,
    );

    fn launch_projectiles(
        &mut self,
        _t: &mut TargetingState,
        _target: Option<EntityRef>,
        _sequence_index: i32,
        _special: bool,
    ) {
    }

    fn projectile_overridden(&self) -> bool {
        false
    }

    fn entry_decides_projectile(&self) -> bool {
        false
    }

    fn entry_fires(&self) -> bool {
        false
    }

    fn entry_action(&self) -> bool {
        false
    }

    fn run_entry_action(&mut self, _target: Option<EntityRef>) {}

    fn run_attack_action(&mut self, _target: Option<EntityRef>) {}

    /// The sequence step's AdditionalOn{Special,Normal}AttackAction (17.456).
    fn run_additional_attack_action(&mut self, _target: Option<EntityRef>, _special: bool) {}

    fn run_attack_self_action(&mut self) {}

    /// `t` is the attacker's targeting, held out of the slot by a visit.
    #[allow(clippy::too_many_arguments)]
    fn area_damage(
        &mut self,
        _t: &TargetingState,
        _x: i32,
        _y: i32,
        _radius: i32,
        _damage: i32,
        _tower_damage: i32,
        _hit_id: i32,
    ) {
    }

    fn buff_on_damage(&mut self, _target: Option<EntityRef>) {}

    fn hit_ended(&mut self) {}

    fn skips_end_of_discarded_hit(&self) -> bool {
        false
    }

    fn hit_listeners(&self) -> bool {
        false
    }

    fn listened_damage(&mut self, damage: i32, _hit_id: i32, _crown_tower: bool) -> i32 {
        damage
    }

    fn attack_ended(&mut self) {}
}
