// Native-derived.
//! A wave's draws on the battle random: its shared rarity slots (0xff8494), then each player's candidates
//! (0xff7adc) in pool order. A zero bound draws nothing.

use super::config::{AugmentConfig, AugmentRow};
use super::Offers;
use crate::battle::battle_random::BattleRandom;

/// No rarity: every wave weight infeasible (libg rarity 5); no candidate matches it.
pub const NO_RARITY: usize = 5;
const GLOBAL: usize = 3;
const RARITY_CALLER: &str = "Augment.rarity (libg 0xff8a28)";
const CANDIDATE_CALLER: &str = "Augment.candidate (libg 0xff7adc)";

/// libg 0xff8834: whether a player's pool augment is out of a slot of rarity `rarity`.
pub fn excluded(side: &Offers, rows: &[AugmentRow], aug: usize, rarity: usize, allow_shown: bool) -> bool {
    let row = &rows[aug];
    (!allow_shown && side.shown.contains(&aug))
        || row.rarity != rarity
        || side.active.contains(&aug)
        // 0xff8834 runs the same-OldSpell check only for a row with an OldSpell (two without one never match).
        || (row.old_spell.is_some() && side.active.iter().any(|&a| rows[a].old_spell == row.old_spell))
}

/// The wave's rarity slots (0xff812c): one draw per slot, or one for them all under SameVariety; with the floor on,
/// `floor` rises to the highest rarity listed.
pub fn rarities(config: &AugmentConfig, wave: usize, sides: &[Offers], floor: &mut usize, random: &mut BattleRandom) -> Vec<usize> {
    let mut list: Vec<usize> = Vec::new();
    if config.draw.same_variety {
        let every_slot = |_: &[usize], _: usize| config.candidates;
        let r = rarity(config, wave, sides, &list, &every_slot, *floor, random);
        list = vec![r; config.candidates];
    } else {
        let this_slot = |list: &[usize], r: usize| 1 + list.iter().filter(|&&s| s == r).count();
        for _ in 0..config.candidates {
            let r = rarity(config, wave, sides, &list, &this_slot, *floor, random);
            list.push(r);
        }
    }
    if config.draw.floor {
        *floor = list.iter().copied().filter(|&r| r <= GLOBAL).fold(*floor, usize::max);
    }
    list
}

/// 0xff8494: a draw between the floor and the ceiling, then up to Global, then the first feasible rarity from the
/// floor without a draw, then any rarity; none past that. `needed`: the pool augments each player must have open.
fn rarity(
    config: &AugmentConfig,
    wave: usize,
    sides: &[Offers],
    list: &[usize],
    needed: &dyn Fn(&[usize], usize) -> usize,
    state: usize,
    random: &mut BattleRandom,
) -> usize {
    let w = &config.waves[wave];
    let feasible = |r: usize| {
        sides.iter().all(|side| {
            let open = side.pool.iter().filter(|&&a| !excluded(side, &config.rows, a, r, w.allow_previously_shown));
            open.count() >= needed(list, r)
        })
    };
    let floor = if config.draw.floor { state } else { 0 };
    let ceiling = if config.draw.floor && config.draw.ceiling { state.min(2) + 1 } else { GLOBAL };
    let mut draw = |low: usize, high: usize| {
        let weights: Vec<i32> =
            (0..w.weights.len()).map(|r| if (low..=high).contains(&r) && feasible(r) { w.weights[r] } else { 0 }).collect();
        pick(&weights, random, RARITY_CALLER)
    };
    if let Some(r) = draw(floor, ceiling) {
        return r;
    }
    if ceiling < GLOBAL && let Some(r) = draw(floor, GLOBAL) {
        return r;
    }
    if floor > 0 {
        if let Some(r) = (state..=GLOBAL).find(|&r| feasible(r)) {
            return r;
        }
        if let Some(r) = draw(0, GLOBAL) {
            return r;
        }
    }
    NO_RARITY
}

/// A player's candidates for the wave's rarity slots, drawn over its pool's Weights in pool order.
pub fn candidates(config: &AugmentConfig, wave: usize, side: &Offers, list: &[usize], random: &mut BattleRandom) -> Vec<usize> {
    let allow = config.waves[wave].allow_previously_shown;
    let mut chosen: Vec<usize> = Vec::new();
    for &rarity in list {
        let weights: Vec<i32> = side
            .pool
            .iter()
            .map(|&a| {
                let out = chosen.contains(&a) || excluded(side, &config.rows, a, rarity, allow);
                if out { 0 } else { config.rows[a].weight }
            })
            .collect();
        if let Some(i) = pick(&weights, random, CANDIDATE_CALLER) {
            chosen.push(side.pool[i]);
        }
    }
    chosen
}

/// The weighted picker: one draw of the weights' sum, the first index whose running sum exceeds it; none
/// (and no draw) when the sum is below one.
fn pick(weights: &[i32], random: &mut BattleRandom, caller: &'static str) -> Option<usize> {
    let sum: i32 = weights.iter().sum();
    if sum < 1 {
        return None;
    }
    let x = random.next(sum, caller);
    let mut running = 0;
    weights.iter().position(|&w| {
        running += w;
        x < running
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(name: &str, old: Option<&str>) -> AugmentRow {
        AugmentRow { name: name.into(), rarity: 2, weight: 20, old_spell: old.map(Into::into), new_spell: name.into() }
    }

    #[test]
    fn same_old_spell_excludes_only_rows_with_one() {
        let rows = vec![row("Knight1", Some("Knight")), row("Knight2", Some("Knight")), row("A", None), row("B", None)];
        let side = Offers { pool: vec![0, 1, 2, 3], active: vec![0, 2], ..Offers::default() };
        assert!(excluded(&side, &rows, 1, 2, true));
        assert!(!excluded(&side, &rows, 3, 2, true));
    }
}
