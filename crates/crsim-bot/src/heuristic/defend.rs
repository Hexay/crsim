use crate::game::Deploy;
use crate::perception::Unit;
use crate::roles;

use super::{Ctx, spells};

/// How far past the river (toward us) an enemy unit counts as a threat.
const THREAT_MARGIN: i32 = 2000;
/// Threats below this base hp are left to the towers.
const TOWER_HANDLES: i64 = 250;
/// Seconds of our nearby dps that must cover a threat group's hp before we stop adding defenders.
const COVER_SECONDS: i64 = 8;
const COVER_RADIUS: i64 = 6000;

/// Answers the most advanced threat group (same lane as its lead) unless our nearby troops already cover it.
pub(super) fn defend(ctx: &Ctx) -> Option<Deploy> {
    let threats: Vec<&Unit> = ctx.enemies().filter(|u| ctx.own_y(u.y) < ctx.half + THREAT_MARGIN).collect();    let lead = *threats.iter().min_by_key(|u| ctx.own_y(u.y))?;
    let group: Vec<&Unit> = threats.iter().copied().filter(|u| ctx.lane_of(u.x) == ctx.lane_of(lead.x)).collect();
    let group_hp: i64 = group.iter().map(|u| u.base_hp() as i64).sum();
    if group_hp < TOWER_HANDLES {
        return None;
    }
    let cover: i64 = ctx
        .ours()
        .filter(|u| u.dist2(lead.x, lead.y) < COVER_RADIUS * COVER_RADIUS)
        .filter(|u| group.iter().any(|t| roles::can_hit(&u.data, &t.data)))
        .map(|u| roles::dps(&u.data))
        .sum();
    if cover * COVER_SECONDS >= group_hp {
        return None;
    }
    if let Some(spell) = spells::best_spell(ctx, &group, true) {
        return Some(spell);
    }
    let score = |c: &&roles::CardInfo| roles::counter_score(c, &group);
    let card = ctx.affordable().max_by_key(score).filter(|c| score(c) > 0)?;
    let back = if card.ranged() { 5000 } else { 2500 };
    Some(ctx.at(card, lead.x, ctx.own_y(lead.y) - back))
}
