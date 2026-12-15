//! LadderMatch's end: the field clearing and drain of the tiebreaker, the king's circle, crowns,
//! the kings and princess towers it looks up, and whether the match is decided.

use crate::battle::battle_entity::{IDS_PER_KIND, KIND_AREA_EFFECT};
use crate::pathfinding::grid_entities::EntityRef;

use super::{ClearedKind, LadderMatch, LadderWorld, NEUTRAL_SIDE};

impl LadderMatch {
    pub(super) fn clear_field(w: &mut impl LadderWorld) -> i32 {
        // Walks the holder's live view by index while removals shift it: an entity right
        // after one removed at once is skipped. Re-read the list each step to keep that.
        let mut count = 0;
        let mut index = 0;
        while index < w.live().len() && w.entity_id(w.live()[index]) < KIND_AREA_EFFECT * IDS_PER_KIND
        {
            index += 1;
        }
        while index < w.live().len() {
            let entity = w.live()[index];
            index += 1;
            match w.cleared_kind(entity) {
                ClearedKind::Cleared => {
                    w.clearing_removal(entity);
                    count += 1;
                    continue;
                }
                ClearedKind::Tower => continue,
                ClearedKind::Other(class) => std::panic::panic_any(crsim_tables::Refusal::new(format!(
                    "the tiebreaker's clearing of {class} {}, which stands in for an object the \
                     battle does not have, is not modelled",
                    w.entity_id(entity)
                ))),
                ClearedKind::Character => {}
            }
            if w.hit_points(entity).is_none() {
                w.clearing_removal(entity);
                count += 1;
                continue;
            }
            if w.side(entity) == NEUTRAL_SIDE {
                std::panic::panic_any(crsim_tables::Refusal::new(format!(
                    "the tiebreaker's clearing of the neutral {}, which it only counts, is not \
                     modelled",
                    w.name(entity)
                )));
            }
            if let Err(e) = w.clearing_kill(entity) {
                panic!("{}", e.message());
            }
            count += 1;
        }
        count
    }

    pub(super) fn drain(w: &mut impl LadderWorld) {
        let step = Self::drain_step(Self::lowest_tower(w));
        for side in 0..2 {
            Self::drain_side(w, side, step);
        }
    }

    pub(super) fn drain_side(w: &mut impl LadderWorld, side: i32, step: i32) {
        for tower in Self::princess_towers(w, side) {
            w.drain(tower, step);
        }
        let king = Self::king(w, side);
        w.drain(king, step);
    }

    pub fn drain_step(lowest: i32) -> i32 {
        if lowest < 21 {
            return 1;
        }
        if lowest < 200 {
            return 10;
        }
        if lowest < 500 {
            return 20;
        }
        if lowest < 1000 { 40 } else { 50 }
    }

    pub(super) fn lowest_tower(w: &mut impl LadderWorld) -> i32 {
        Self::lowest_tower_of(w, 0).min(Self::lowest_tower_of(w, 1))
    }

    fn lowest_tower_of(w: &mut impl LadderWorld, side: i32) -> i32 {
        let king = Self::king(w, side);
        let mut lowest = hit_points(w, king);
        for tower in Self::princess_towers(w, side) {
            lowest = lowest.min(hit_points(w, tower));
        }
        lowest
    }

    pub(super) fn lowest_tied(w: &mut impl LadderWorld) -> bool {
        Self::lowest_tower_of(w, 0) == Self::lowest_tower_of(w, 1)
    }

    pub(super) fn end(w: &mut impl LadderWorld) {
        if w.ladder().ended {
            return;
        }
        w.ladder_mut().ended = true;
        w.set_match_ended(true);
        w.draw_at_end();
        w.ladder_mut().timeline.freeze();
        w.ladder_mut().end_timer_ms = 1;
        let taken0 = Self::crowns(w, 0);
        let taken1 = Self::crowns(w, 1);
        w.ladder_mut().winner = if taken0 < taken1 {
            1
        } else if taken0 > taken1 {
            0
        } else {
            -1
        };
    }

    pub(super) fn tiebreaker_armed(w: &mut impl LadderWorld) -> bool {
        // R3: TvT runs 1v1's tiebreaker over the team's pool and both princesses (team.rs princess_towers):
        // battle 20261129-075238 drains them until side 3's princess falls @6218, -075033 draws @6067.
        Self::crowns(w, 0) == Self::crowns(w, 1)
            && !w.ladder().tiebreak_done
            && !w.ladder().ended
            && w.ladder().touchdown.is_none()
    }

    pub(super) fn circle(w: &mut impl LadderWorld, king: EntityRef) {
        w.ladder_mut().circle_ms += 50;
        let duration = w.ladder().end_delay_ms / 2;
        let arena_length = w.ladder().arena_length;
        let mut radius = arena_length;
        if duration >= 1 {
            radius = arena_length * w.ladder().circle_ms.min(duration) / duration;
        }
        let (x, y) = w.position(king);
        let king_side = w.side(king);
        let by_team = w.ladder().is_team_vs_team();
        for entity in w.live() {
            if !w.is_world_entity(entity) {
                continue;
            }
            let (px, py) = w.position(entity);
            let circled = if by_team {
                Self::team_circled(w, entity, king_side)
            } else {
                w.side(entity) == king_side
            };
            if circled
                && w.hit_points(entity).is_some_and(|hp| hp > 0)
                && inside(px, py, x, y, radius)
            {
                w.circle_kill(entity, radius);
            }
        }
    }

    /// Keyed by team: `other` is the enemy team, read through its primary king.
    pub fn crowns(w: &mut impl LadderWorld, of_team: i32) -> i32 {
        if let Some(touchdown) = &w.ladder().touchdown {
            return touchdown.touchdowns(of_team);
        }
        let other = of_team ^ 1;
        if !Self::king_alive(w, other) {
            return 3;
        }
        Self::cache_princess_towers(w, other);
        let towers = w.ladder().listed_princess_towers[other as usize].as_deref().unwrap_or_default();
        let princess_towers = towers.iter().filter(|&&tower| w.is_listed(tower)).count() as i32;
        2 - princess_towers.min(2)
    }

    /// Lists the side's princess towers the first time it is asked (`listed_princess_towers`).
    fn cache_princess_towers(w: &mut impl LadderWorld, side: i32) {
        if w.ladder().listed_princess_towers[side as usize].is_none() {
            let towers = Self::princess_towers(w, side);
            w.ladder_mut().listed_princess_towers[side as usize] = Some(towers);
        }
    }

    pub(super) fn king(w: &mut impl LadderWorld, side: i32) -> EntityRef {
        if let Some(king) = w.ladder().kings[side as usize] {
            return king;
        }
        for entity in w.live() {
            if let Some((true, _)) = w.tower_rows(entity)
                && w.side(entity) == side
            {
                w.ladder_mut().kings[side as usize] = Some(entity);
                return entity;
            }
        }
        panic!("side {side} has no king tower");
    }

    fn king_alive(w: &mut impl LadderWorld, side: i32) -> bool {
        let king = Self::king(w, side);
        w.hit_points(king).is_some_and(|hp| hp > 0)
    }

    pub fn decided(w: &mut impl LadderWorld) -> bool {
        if let Some(touchdown) = &w.ladder().touchdown {
            return w.ladder().touchdown_decided(touchdown);
        }
        if w.ladder().end_timer_ms > 0 {
            return true;
        }
        if !Self::king_alive(w, 0) || !Self::king_alive(w, 1) {
            return true;
        }
        let overtime = w.ladder().timeline.overtime();
        if overtime && Self::crowns(w, 0) != Self::crowns(w, 1) {
            return true;
        }
        w.ladder().timeline.time_up()
    }
}

/// A tower's current hit points; a tower always has them.
fn hit_points(w: &impl LadderWorld, tower: EntityRef) -> i32 {
    w.hit_points(tower).expect("a tower has hit points")
}

pub(super) fn inside(px: i32, py: i32, cx: i32, cy: i32, radius: i32) -> bool {
    let dx = cx - px;
    let dy = cy - py;
    if dx > radius || dx < -radius || dy > radius || dy < -radius {
        return false;
    }
    if radius > 0x7ffe {
        panic!("a circle wider than the standard arena's length");
    }
    // Two squares up to 0x7ffe each may pass i32::MAX: the sum wraps on purpose and compares unsigned.
    (dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy)) as u32) <= ((radius * radius) as u32)
}
