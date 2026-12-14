//! One damage event reaching a hit-points object: the entry's guards and buff scaling, the dedupe
//! bookkeeping, and the subtraction (shield first, overkill removed, clamp to zero on a death).

use super::damage_queries::DamageQueries;
use super::damage_result::DamageResult;
use super::hit_points::HitPoints;
use crate::pathfinding::math::fixed_math;

pub fn damage(
    hit_points: &mut HitPoints,
    mut damage: i32,
    dedupe_id: i32,
    direction_x: i32,
    direction_y: i32,
    queries: &mut impl DamageQueries,
) -> DamageResult {
    if queries.damage_forbidden()
        || queries.immune()
        || queries.hidden()
        || queries.untouchable()
        || damage < 1
    {
        return DamageResult::NOTHING;
    }
    if queries.target_has_buff_component() {
        damage = queries.modify_damage(damage).max(1);
        let extra = queries.extra_damage();
        if extra > 0 {
            damage += extra;
        }
        if queries.attacker_has_buff_component() {
            damage = scale(damage, queries.attacker_damage_percent());
            if queries.crown_tower_target() {
                damage = scale(damage, queries.attacker_crown_tower_percent());
            }
        }
    }
    damage = queries.heard(damage);
    if damage == 0 {
        return DamageResult::NOTHING;
    }
    bookkeeping(
        hit_points,
        damage,
        dedupe_id,
        direction_x,
        direction_y,
        queries,
    )
}

/// A buff's damage over time: refused where damage is forbidden or the target is hidden.
pub fn over_time(
    hit_points: &mut HitPoints,
    damage: i32,
    queries: &mut impl DamageQueries,
) -> DamageResult {
    if queries.damage_forbidden() || queries.hidden() {
        return DamageResult::NOTHING;
    }
    let amount = entry_reduction(damage, queries);
    bookkeeping(hit_points, amount, 0, 0, 0, queries)
}

/// `kill(HitPoints, DamageQueries)`: a kill of the hit points as they are now.
pub fn kill(hit_points: &mut HitPoints, queries: &mut impl DamageQueries) -> DamageResult {
    let amount = hit_points.hit_points;
    kill_queued(hit_points, amount, queries)
}

/// `kill(HitPoints, int, DamageQueries)`: a queued kill of `amount`, ignoring the battle's holds.
pub fn kill_queued(
    hit_points: &mut HitPoints,
    amount: i32,
    queries: &mut impl DamageQueries,
) -> DamageResult {
    queries.hit_counted();
    queries.hit_applied();
    // A kill pierces immunity: an unkillable object dies of it all the same.
    let amount = entry_reduction(amount, queries);
    subtract(hit_points, amount, 0, 0, queries, true, true)
}

/// One step of a tiebreaker's drain, passing the battle's holds.
pub fn drain(
    hit_points: &mut HitPoints,
    damage: i32,
    queries: &mut impl DamageQueries,
) -> DamageResult {
    if queries.untouchable() {
        return DamageResult::NOTHING;
    }
    if queries.unkillable() {
        std::panic::panic_any(crsim_tables::Refusal::new(
            "a drain on an unkillable object, whether it pierces the object's immunity is not \
             established",
        ));
    }
    queries.hit_counted();
    queries.hit_applied();
    subtract(hit_points, damage, 0, 0, queries, true, false)
}

pub fn kamikaze_drain(
    hit_points: &mut HitPoints,
    damage: i32,
    queries: &mut impl DamageQueries,
) -> DamageResult {
    if queries.damage_forbidden() {
        return DamageResult::NOTHING;
    }
    drain(hit_points, damage, queries)
}

/// A typed hit, the pipeline already run. Its amount is what the shield lost when a shield was
/// up before the hit, else what the hit points lost.
pub fn typed_hit(
    hit_points: &mut HitPoints,
    mut amount: i32,
    damage_id: i32,
    direction_x: i32,
    direction_y: i32,
    queries: &mut impl DamageQueries,
) -> DamageResult {
    // Whether a typed hit asks the hidden test is untraced; it refuses as an ordinary entry does.
    if queries.damage_held() || queries.hidden() || queries.untouchable() {
        return DamageResult::NOTHING;
    }
    if amount >= 1 {
        amount = entry_reduction(amount, queries);
        amount = queries.heard(amount);
        if amount == 0 {
            return DamageResult::NOTHING;
        }
    }
    if damage_id != 0 && hit_points.is_dedupe_listed(damage_id) {
        return DamageResult::NOTHING;
    }
    let shield_before = hit_points.shield;
    let hit_points_before = hit_points.hit_points;
    if damage_id != 0 {
        hit_points.list_dedupe(damage_id, queries.battle_tick());
    }
    queries.hit_counted();
    queries.hit_applied();
    let result = subtract(
        hit_points,
        amount,
        direction_x,
        direction_y,
        queries,
        false,
        false,
    );
    let lost = if shield_before > 0 {
        shield_before - hit_points.shield
    } else {
        hit_points_before - hit_points.hit_points
    };
    DamageResult {
        landed: result.landed,
        applied: lost,
        died: result.died,
        accepted: result.accepted,
    }
}

/// The entry's damage reduction, asked of every queued hit whatever its own stage took off before,
/// so a typed hit and a buff's damage over time lose it twice.
fn entry_reduction(amount: i32, queries: &mut impl DamageQueries) -> i32 {
    if amount < 1 || !queries.target_has_buff_component() {
        return amount;
    }
    queries.modify_damage(amount).max(1)
}

fn scale(damage: i32, percent: i32) -> i32 {
    fixed_math::div_or_zero(percent * damage, 100).max(1)
}

fn bookkeeping(
    hit_points: &mut HitPoints,
    damage: i32,
    dedupe_id: i32,
    direction_x: i32,
    direction_y: i32,
    queries: &mut impl DamageQueries,
) -> DamageResult {
    if queries.damage_held() || queries.untouchable() {
        return DamageResult::NOTHING;
    }
    if dedupe_id != 0 {
        if hit_points.is_dedupe_listed(dedupe_id) {
            hit_points.refresh_dedupe(dedupe_id, queries.battle_tick());
            return DamageResult::NOTHING;
        }
        hit_points.list_dedupe(dedupe_id, queries.battle_tick());
    }
    queries.hit_counted();
    queries.hit_applied();
    subtract(
        hit_points,
        damage,
        direction_x,
        direction_y,
        queries,
        false,
        false,
    )
}

/// After the battle's end it takes nothing and answers `ENDED` (not landed, yet accepted).
#[allow(clippy::too_many_arguments)]
fn subtract(
    hit_points: &mut HitPoints,
    mut damage: i32,
    direction_x: i32,
    direction_y: i32,
    queries: &mut impl DamageQueries,
    ignore_holds: bool,
    pierces_immunity: bool,
) -> DamageResult {
    if !ignore_holds && queries.battle_ended() {
        return DamageResult::ENDED;
    }
    if hit_points.hit_points < 1 {
        // Already dead: accepted, and the whole amount still counts for the on-damage action.
        if damage >= 1 {
            queries.hit_points_taken(damage);
        }
        return DamageResult::new(true, 0, false);
    }
    queries.before_subtraction();
    let mut applied;
    let shield = hit_points.shield;
    if shield >= 1 {
        applied = shield.min(damage);
        hit_points.shield = (shield - damage).max(0);
        // Whatever the shield could not absorb is lost with it.
        damage = 0;
    } else {
        applied = damage;
    }
    hit_points.hit_points -= damage;
    if hit_points.hit_points < 0 {
        applied += hit_points.hit_points;
    }
    if !pierces_immunity && queries.unkillable() && hit_points.hit_points < 1 {
        hit_points.hit_points = 1;
    }
    let died = hit_points.hit_points < 1;
    if died {
        hit_points.last_hit_heading = fixed_math::angle_of_vector(direction_x, direction_y);
        if hit_points.hit_points < 0 {
            hit_points.hit_points = 0;
        }
    }
    if damage >= 1 {
        queries.hit_points_taken(damage);
    }
    DamageResult::new(true, applied, died)
}
