//! What the damage chain asks about its target, the attacker and the battle; every default is the
//! answer of a plain unit or tower in a running standard battle.

pub trait DamageQueries {
    fn damage_forbidden(&self) -> bool {
        false
    }

    fn immune(&self) -> bool {
        false
    }

    fn hidden(&self) -> bool {
        false
    }

    fn untouchable(&self) -> bool {
        false
    }

    /// From the first step of a Ladder tiebreaker on; a kill and the tiebreaker's drain pass it.
    fn damage_held(&self) -> bool {
        false
    }

    /// From a match's end on; a kill and the tiebreaker's drain pass it.
    fn battle_ended(&self) -> bool {
        false
    }

    fn target_has_buff_component(&self) -> bool {
        true
    }

    fn modify_damage(&mut self, damage: i32) -> i32 {
        damage
    }

    fn extra_damage(&mut self) -> i32 {
        0
    }

    fn attacker_has_buff_component(&self) -> bool {
        true
    }

    fn attacker_damage_percent(&self) -> i32 {
        100
    }

    fn attacker_crown_tower_percent(&self) -> i32 {
        100
    }

    fn crown_tower_target(&self) -> bool {
        false
    }

    /// The target's running actions hear of the hit and may change it; 0 deals nothing.
    fn heard(&mut self, amount: i32) -> i32 {
        amount
    }

    fn hit_counted(&mut self) {}

    /// The hit reaches the hit points (libg HitpointComp_applyHit, whose own refusals come after it zeroes the doom).
    fn hit_applied(&mut self) {}

    fn before_subtraction(&mut self) {}

    /// Told with the amount before the overkill of a killing hit is removed.
    fn hit_points_taken(&mut self, _amount: i32) {}

    fn unkillable(&self) -> bool {
        false
    }

    fn battle_tick(&self) -> i32 {
        0
    }
}

/// `DamageQueries.STANDARD`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StandardDamageQueries;

impl DamageQueries for StandardDamageQueries {}
