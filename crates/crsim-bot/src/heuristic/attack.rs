use crate::game::Deploy;
use crate::perception::Unit;
use crate::roles::{self, CardInfo};

use super::Ctx;

const LEAK_ELIXIR: i32 = 10;
const PUSH_ELIXIR: i32 = 9;
/// push_gate: elixir lead for a back push in single elixir.
const PUSH_LEAD: i32 = 2;
/// push_gate: a card counters our win condition if it removes this share (‰) of its hp before falling.
const COUNTER_PERMILLE: i64 = 600;
/// push_gate under revealed info: the chance (‰) an unseen hand card counters our win condition.
const UNKNOWN_COUNTER_PERMILLE: i64 = 300;
/// punish: the opponent is broke at or below this, with this much value (milli-elixir) on its half.
const PUNISH_BROKE: i32 = 2;
const PUNISH_COMMITTED: i64 = 4000;

/// Ranged or dps support behind our own win condition once it nears the bridge.
pub(super) fn support(ctx: &Ctx) -> Option<Deploy> {
    let tank = ctx.ours().find(|u| {
        let y = ctx.own_y(u.y);
        u.data.target_only_buildings && y > ctx.half - 6000 && y < ctx.half + 4000
    })?;
    let escorts = ctx.ours().filter(|u| !u.data.target_only_buildings && u.dist2(tank.x, tank.y) < 4000 * 4000).count();
    if escorts >= 2 {
        return None;
    }
    let card = ctx
        .affordable()
        .filter(|c| c.troop().is_some() && !c.win_condition())
        .max_by_key(|c| (c.ranged(), c.cost))?;
    Some(ctx.at(card, tank.x, ctx.own_y(tank.y) - 2500))
}

pub(super) fn push(ctx: &Ctx) -> Option<Deploy> {
    let card = ctx.affordable().find(|c| c.win_condition())?;
    if ctx.knobs.punish
        && let Some(lane) = punish_lane(ctx)
    {
        return Some(ctx.at(card, lane, ctx.half - 1000));
    }
    let lane = ctx.weak_lane();
    if !ctx.knobs.push_gate {
        if ctx.elixir >= PUSH_ELIXIR {
            return Some(ctx.at(card, lane, 1500));
        }
        if ctx.opp_elixir <= 3 && ctx.elixir > card.cost {
            return Some(ctx.at(card, lane, ctx.half - 1000));
        }
        return None;
    }
    let bridge = (ctx.double_elixir() && ctx.elixir >= 7) || (ctx.opp_elixir <= 3 && ctx.elixir > card.cost);
    let few_counters = counters_in_hand(ctx, card) <= 1000;
    if bridge && few_counters {
        return Some(ctx.at(card, lane, ctx.half - 1000));
    }
    let lead = ctx.elixir - ctx.opp_elixir >= PUSH_LEAD && few_counters;
    if ctx.elixir >= PUSH_ELIXIR || lead {
        return Some(ctx.at(card, lane, 1500));
    }
    None
}

/// The opponent spent itself on a push: its committed lane's opposite bridge.
fn punish_lane(ctx: &Ctx) -> Option<i32> {
    if ctx.opp_elixir > PUNISH_BROKE {
        return None;
    }
    let committed: Vec<&Unit> = ctx.enemies().filter(|u| ctx.own_y(u.y) > ctx.half).collect();
    if committed.iter().map(|u| ctx.value(u)).sum::<i64>() < PUNISH_COMMITTED {
        return None;
    }
    let right = committed.iter().filter(|u| ctx.lane_of(u.x)).count() * 2 > committed.len();
    Some(if right { ctx.width / 2 - 5500 } else { ctx.width / 2 + 5500 })
}

/// Expected opponent hand cards (‰) that would trade well into our win condition; an unseen slot counts
/// `UNKNOWN_COUNTER_PERMILLE`.
fn counters_in_hand(ctx: &Ctx, card: &CardInfo) -> i64 {
    let Some(unit) = card.troop() else { return 0 };
    let hp = unit.hitpoints;
    let ours = Unit { side: ctx.side, x: 0, y: 0, hp, max_hp: hp, data: unit.clone() };
    let threshold = hp as i64 * COUNTER_PERMILLE / 1000;
    let known = ctx.opp_hand.iter().filter(|c| roles::counter_score(c, &[&ours]) * c.cost as i64 / 100 >= threshold);
    known.count() as i64 * 1000 + ctx.opp_unknown as i64 * UNKNOWN_COUNTER_PERMILLE
}

pub(super) fn spend(ctx: &Ctx) -> Option<Deploy> {
    if ctx.elixir < LEAK_ELIXIR - i32::from(ctx.knobs.early_spend) {
        return None;
    }
    let card = ctx.affordable().filter(|c| c.troop().is_some()).min_by_key(|c| (c.win_condition(), c.cost))?;
    Some(ctx.at(card, ctx.weak_lane(), 1000))
}
