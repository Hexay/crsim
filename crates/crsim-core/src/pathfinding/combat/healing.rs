//! A heal of a hit-points object: a shield that is up takes it all, a dead object takes none, else
//! the hit points rise to a cap (32-bit arithmetic throughout).

use super::hit_points::HitPoints;

/// The cap keeps existing over-heal; it is one less for a king tower below its maximum, else an
/// over-heal percentage of 1 or more replaces it, possibly lowering the hit points.
pub fn heal(hp: &mut HitPoints, amount: i32, over_heal_percent: i32, king_tower: bool) {
    if amount < 1 {
        return;
    }
    if hp.shield >= 1 {
        hp.shield = hp.shield_maximum.min(hp.shield.wrapping_add(amount));
        return;
    }
    let before = hp.hit_points;
    if before < 1 {
        return;
    }
    let mut cap = before.max(hp.maximum);
    if king_tower && hp.hit_points < hp.maximum {
        cap -= 1;
    } else if over_heal_percent >= 1 {
        cap = hp.maximum.wrapping_mul(over_heal_percent) / 100;
    }
    hp.hit_points = cap.min(hp.hit_points.wrapping_add(amount));
}
