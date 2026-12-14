use crate::game::Deploy;
use crate::perception::Unit;
use crate::roles::{self, CardInfo, Kind};

use super::Ctx;

/// v0: a spell is cast when it removes this many times its own damage (in tenths).
const SPELL_VALUE_TENTHS: i64 = 18;
/// A troop card deploying at least this many units is a swarm.
const SWARM_COUNT: i32 = 3;
/// Revealed info: this many unseen opponent hand slots count as holding a swarm.
const UNKNOWN_SWARM_SLOTS: usize = 2;

/// The affordable spell with the most value centred on one of `targets`, if it clears the bar.
/// `defending`: the targets are a threat group on our half (the small spell may be used on them).
pub(super) fn best_spell(ctx: &Ctx, targets: &[&Unit], defending: bool) -> Option<Deploy> {
    let enemies: Vec<&Unit> = ctx.enemies().collect();
    let mut best: Option<(i64, Deploy)> = None;
    for card in ctx.affordable() {
        let Kind::Spell { damage, .. } = card.kind else { continue };
        if ctx.knobs.hold_small_spell && !defending && is_small_spell(ctx, card) && opp_holds_swarm(ctx) {
            continue;
        }
        for t in targets {
            // Defensive spells save tower hp, so only offensive ones must pay for themselves in elixir.
            let (value, bar) = if ctx.knobs.elixir_spells && !defending {
                (elixir_killed(ctx, card, &enemies, t.x, t.y), card.cost as i64 * 1000)
            } else {
                (roles::spell_value(card, &enemies, t.x, t.y) * 10, damage as i64 * SPELL_VALUE_TENTHS)
            };
            if value >= bar && best.as_ref().is_none_or(|(v, _)| value > *v) {
                best = Some((value, ctx.at(card, t.x, ctx.own_y(t.y))));
            }
        }
    }
    best.map(|(_, d)| d)
}

pub(super) fn value_spell(ctx: &Ctx) -> Option<Deploy> {
    let enemies: Vec<&Unit> = ctx.enemies().collect();
    best_spell(ctx, &enemies, false)
}

/// Milli-elixir of enemy units a spell at (x, y) removes: each unit's value × the share of its full hp taken.
fn elixir_killed(ctx: &Ctx, card: &CardInfo, enemies: &[&Unit], x: i32, y: i32) -> i64 {
    let Kind::Spell { damage, radius } = card.kind else { return 0 };
    let r2 = radius as i64 * radius as i64;
    enemies
        .iter()
        .filter(|u| u.dist2(x, y) <= r2)
        .map(|u| ctx.value(u) * damage.min(u.base_hp()) as i64 / u.data.hitpoints.max(1) as i64)
        .sum()
}

/// Our cheapest spell in hand is the one to keep for swarms.
fn is_small_spell(ctx: &Ctx, card: &CardInfo) -> bool {
    ctx.hand.iter().filter(|c| matches!(c.kind, Kind::Spell { .. })).all(|c| c.cost >= card.cost)
}

/// A known swarm in hand, or enough unseen slots that one is likely.
fn opp_holds_swarm(ctx: &Ctx) -> bool {
    ctx.opp_unknown >= UNKNOWN_SWARM_SLOTS
        || ctx.opp_hand.iter().any(|c| matches!(c.kind, Kind::Troop { count, .. } if count >= SWARM_COUNT))
}
