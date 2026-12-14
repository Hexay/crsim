// Native-derived.
//! A draft's offers, drawn from the battle seed by a random of their own (not the battle's), as libg draws
//! them: FUN_00e288e0 → FUN_00e28b90 for DraftCompetitive, FUN_00e268e0 for Draft. The offers array holds
//! `choices` cards per side per round: side s, round k, choice c is `offer(s, k, c)`.

use std::collections::{BTreeMap, BTreeSet};

use crsim_tables::battle::data::game_tables::GameTables;

use crate::battle::battle_random::BattleRandom;
use crate::battle::replay::scenario_error::{Scenario, ScenarioError};

const SPELL_SETS: &str = "spell_sets";
const DRAFT_DECKS: &str = "draft_deck";
pub(super) const CARD_TABLES: [&str; 3] = ["spells_characters", "spells_buildings", "spells_other"];
/// The draft_deck row each selection draws from when its event names none (every walked event names it); a
/// Touchdown mode's Draft has its own (libg 0x1016bd8, GameModeData_isTouchdown).
const DRAFT_ROW: &str = "Draft_v1";
const TOUCHDOWN_ROW: &str = "Draft_Touchdown_v1";
const COMPETITIVE_ROW: &str = "Draft_Competitive";
const CALLER: &str = "draft offers (libg FUN_00e28b90 / FUN_00e268e0)";
/// Sets per draft: one per round.
const ROUNDS: usize = 8;
const PLAYERS: usize = 2;
/// A DraftCompetitive draw that fails retries with the seed plus one, this many times in all.
const COMPETITIVE_ATTEMPTS: i32 = 100;
const OPTIONAL_TRIES: i32 = 999;
const CARD_TRIES: i32 = 99;
/// Draft: the cards offered, two per set, and the random draws a card gets before the set's order.
const DRAFT_CARDS: usize = 16;
const TAKE_TRIES: i32 = 128;

pub(super) type Sets = BTreeMap<String, Vec<String>>;

/// The choices per pick: Draft 2 (the card not taken goes to the opponent), DraftCompetitive 3.
pub(super) fn choices(competitive: bool) -> usize {
    if competitive { 3 } else { 2 }
}

/// The card side `side` is offered in round `round` as choice `choice`.
pub(super) fn offer(offers: &[String], competitive: bool, side: usize, round: usize, choice: usize) -> &str {
    &offers[choice + choices(competitive) * (side + PLAYERS * round)]
}

/// The draft_deck row a draft draws from: the event's DraftDeck, else the selection's own row.
pub(super) fn deck_row(event_deck: Option<&str>, competitive: bool, touchdown: bool) -> &str {
    let own = match (competitive, touchdown) {
        (true, _) => COMPETITIVE_ROW,
        (false, true) => TOUCHDOWN_ROW,
        (false, false) => DRAFT_ROW,
    };
    event_deck.unwrap_or(own)
}

/// The offers for a battle seed from the draft_deck row `row`, none of `excluded`, or the feature that refuses
/// them (`input` names the seed).
pub(super) fn draw(tables: &GameTables, competitive: bool, row: &str, seed: i32, excluded: &[String]) -> Scenario<Vec<String>> {
    if competitive && !excluded.is_empty() {
        return Err(refusal(format!("a {COMPETITIVE_ROW} draw for a second pair of players, which no native shows")));
    }
    let names = tables.table_names();
    if let Some(missing) = [SPELL_SETS, DRAFT_DECKS].into_iter().find(|t| !names.iter().any(|n| n == t)) {
        return Err(refusal(format!("a draft's offers, which read the table {missing} the tables lack")));
    }
    let mut sets = Sets::new();
    for row in tables.table(SPELL_SETS)?.rows() {
        sets.insert(row.name().to_owned(), row.strings("Spells")?);
    }
    if !tables.table(DRAFT_DECKS)?.has(row) {
        return Err(refusal(format!("the draft deck {row}, which the table {DRAFT_DECKS} lacks")));
    }
    let deck = tables.table(DRAFT_DECKS)?.row(row)?;
    if deck.bool("UseAllRequired")? {
        return Err(refusal(format!("the draft deck {} with UseAllRequired, whose draw is not established", deck.name())));
    }
    let (required, optional) = (deck.strings("RequiredSets")?, deck.strings("OptionalSets")?);
    for name in required.iter().chain(&optional) {
        if sets.get(name).is_none_or(Vec::is_empty) {
            return Err(refusal(format!("the draft set {name}, which names no card")));
        }
    }
    let offers = if competitive {
        competitive_offers(&sets, &required, &optional, seed)
            .ok_or_else(|| refusal(format!("a {COMPETITIVE_ROW} draw that fails all {COMPETITIVE_ATTEMPTS} attempts")))?
    } else {
        let mut pool = BTreeSet::new();
        for table in CARD_TABLES {
            pool.extend(tables.table(table)?.rows().map(|r| r.name().to_owned()));
        }
        for card in excluded {
            pool.remove(card);
        }
        draft_offers(&sets, &required, &optional, &mut pool, &mut BattleRandom::new(seed))
            .ok_or_else(|| refusal(format!("a {row} draw whose sets leave its Draft_AllRandom fill, which is not established")))?
    };
    Ok(offers)
}

fn refusal(feature: String) -> ScenarioError {
    ScenarioError::unsupported(feature, "rndSeed")
}

fn index(rng: &mut BattleRandom, len: usize) -> usize {
    rng.next(len as i32, CALLER) as usize
}

/// `for n = len..2: swap(n - 1, rng(n))`, on `units` units of `width` entries each.
fn shuffle<T>(rng: &mut BattleRandom, items: &mut [T], width: usize) {
    for n in (2..=items.len() / width).rev() {
        let j = index(rng, n);
        for w in 0..width {
            items.swap((n - 1) * width + w, j * width + w);
        }
    }
}

/// DraftCompetitive: the first attempt from `seed + attempt` that draws.
pub(super) fn competitive_offers(sets: &Sets, required: &[String], optional: &[String], seed: i32) -> Option<Vec<String>> {
    (0..COMPETITIVE_ATTEMPTS)
        .find_map(|attempt| competitive_attempt(sets, required, optional, &mut BattleRandom::new(seed.wrapping_add(attempt))))
}

/// The required sets, optional ones drawn until ROUNDS distinct, shuffled; then per set PLAYERS × choices cards,
/// distinct over all the offers.
pub(super) fn competitive_attempt(
    sets: &Sets,
    required: &[String],
    optional: &[String],
    rng: &mut BattleRandom,
) -> Option<Vec<String>> {
    let mut chosen: Vec<&str> = required.iter().map(String::as_str).collect();
    if chosen.len() > ROUNDS || chosen.len() + optional.len() < ROUNDS {
        return None;
    }
    let mut tries = 0;
    while chosen.len() < ROUNDS {
        if tries == OPTIONAL_TRIES {
            return None;
        }
        tries += 1;
        let set = optional[index(rng, optional.len())].as_str();
        if !chosen.contains(&set) {
            chosen.push(set);
        }
    }
    shuffle(rng, &mut chosen, 1);
    let mut out: Vec<String> = Vec::new();
    for set in chosen {
        let spells = &sets[set];
        for _ in 0..PLAYERS * choices(true) {
            let card = (0..CARD_TRIES).map(|_| &spells[index(rng, spells.len())]).find(|c| !out.contains(*c))?;
            out.push(card.clone());
        }
    }
    Some(out)
}

/// Draft: a pair from each required set in order, then from optional sets in a shuffled order popped from its
/// end, until DRAFT_CARDS; the pairs shuffled as units. None when the sets leave fewer (the AllRandom fill).
pub(super) fn draft_offers(
    sets: &Sets,
    required: &[String],
    optional: &[String],
    pool: &mut BTreeSet<String>,
    rng: &mut BattleRandom,
) -> Option<Vec<String>> {
    let mut out = Vec::new();
    let mut used: Vec<&str> = Vec::new();
    for name in required {
        if !used.contains(&name.as_str()) && pair(&mut out, pool, &sets[name], rng) {
            used.push(name);
        }
    }
    if out.len() < DRAFT_CARDS {
        let mut order: Vec<usize> = (0..optional.len()).collect();
        shuffle(rng, &mut order, 1);
        while out.len() < DRAFT_CARDS {
            let Some(at) = order.pop() else { break };
            let name = optional[at].as_str();
            if !used.contains(&name) && pair(&mut out, pool, &sets[name], rng) {
                used.push(name);
            }
        }
    }
    if out.len() != DRAFT_CARDS {
        return None;
    }
    shuffle(rng, &mut out, 2);
    Some(out)
}

/// Two cards of `spells` still in the pool; a card taken alone stays out of the pool (libg FUN_00e28574).
fn pair(out: &mut Vec<String>, pool: &mut BTreeSet<String>, spells: &[String], rng: &mut BattleRandom) -> bool {
    if out.len() + 2 > DRAFT_CARDS {
        return false;
    }
    let first = take(pool, spells, rng);
    let second = take(pool, spells, rng);
    match (first, second) {
        (Some(a), Some(b)) => {
            out.extend([a, b]);
            true
        }
        _ => false,
    }
}

/// A card of `spells` still in the pool: TAKE_TRIES random draws, then the set in order (libg FUN_012f0080).
fn take(pool: &mut BTreeSet<String>, spells: &[String], rng: &mut BattleRandom) -> Option<String> {
    for _ in 0..TAKE_TRIES {
        let card = &spells[index(rng, spells.len())];
        if pool.remove(card) {
            return Some(card.clone());
        }
    }
    let card = spells.iter().find(|c| pool.contains(*c))?.clone();
    pool.remove(&card);
    Some(card)
}

#[cfg(test)]
mod tests;
