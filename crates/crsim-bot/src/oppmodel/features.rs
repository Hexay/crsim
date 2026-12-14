//! Wide per-candidate features for learned card-choice models: one row per (play, hand card), everything the sim
//! knows at the play that the count tables can't absorb. Side-local, x canonical (Situation::canon_x).
//! The opponent's hand is read whole (perfect information): a ceiling, not what a live bot sees.

use std::fmt::Write;

use super::record::PlayRecord;
use crate::deckinfo::DeckInfo;
use crate::game::Game;
use crate::perception::{self, Unit};
use crate::roles::{self, CardInfo, Kind};

/// Base (level-1) hit points from which a unit counts as a tank; below SWARM_HP it counts as a swarm body.
const TANK_HP: i32 = 1500;
const SWARM_HP: i32 = 300;
const TOP_UNITS: usize = 3;
const HISTORY: usize = 2;

#[derive(Clone)]
pub enum Cell {
    N(f64),
    S(String),
}

/// Plays so far, per side: (card, tick), oldest first.
#[derive(Default)]
pub struct History([Vec<(String, i32)>; 2]);

impl History {
    pub fn push(&mut self, side: i32, card: &str, tick: i32) {
        self.0[side as usize].push((card.to_owned(), tick));
    }

    fn recent(&self, side: i32, back: usize) -> Option<&(String, i32)> {
        let v = &self.0[side as usize];
        v.len().checked_sub(back + 1).map(|i| &v[i])
    }
}

/// Elixir-value sums of a unit group by role: [all, air, ground, tank, building-targeting, ranged, splash], swarm bodies.
fn roles_of<'a>(units: impl Iterator<Item = &'a Unit>, deck: &DeckInfo) -> ([f64; 7], f64) {
    let mut v = [0.0; 7];
    let mut swarm = 0.0;
    for u in units {
        let d = &u.data;
        let value = perception::value_of(&deck.values, u) as f64 / 1000.0;
        let flags = [true, d.air, !d.air, d.hitpoints >= TANK_HP, d.target_only_buildings, d.range >= roles::RANGED, d.area_damage_radius > 0];
        for (s, on) in v.iter_mut().zip(flags) {
            *s += if on { value } else { 0.0 };
        }
        swarm += f64::from(u8::from(d.hitpoints < SWARM_HP));
    }
    (v, swarm)
}

fn push_roles(out: &mut Vec<(String, Cell)>, prefix: &str, (v, swarm): ([f64; 7], f64)) {
    for (name, x) in ["all", "air", "ground", "tank", "bldg", "ranged", "splash"].iter().zip(v) {
        out.push((format!("{prefix}_{name}"), Cell::N(x)));
    }
    out.push((format!("{prefix}_swarm"), Cell::N(swarm)));
}

/// The situation columns shared by every candidate of a play.
fn shared(game: &Game, p: &PlayRecord, deck: &DeckInfo, hist: &History) -> Vec<(String, Cell)> {
    let side = p.side;
    let s = &p.situation;
    let (_, height) = game.arena_size();
    let half = height / 2;
    let local = |u: &Unit| game.mirror_y(side, u.y);
    let units = perception::units(game);
    let mut out: Vec<(String, Cell)> = s.vec.iter().enumerate().map(|(i, v)| (format!("v{i}"), Cell::N(f64::from(*v)))).collect();
    out.push(("tick".into(), Cell::N(f64::from(p.tick))));
    let opp_elixir = game.free_elixir(1 - side);
    out.push(("elixir".into(), Cell::N(f64::from(p.elixir))));
    out.push(("opp_elixir".into(), Cell::N(f64::from(opp_elixir))));
    out.push(("elixir_lead".into(), Cell::N(f64::from(p.elixir - opp_elixir))));
    for t in game.towers().iter().filter(|t| t.king) {
        let name = if t.side == side { "own_king" } else { "opp_king" };
        out.push((name.into(), Cell::N(f64::from(t.hp) / f64::from(t.max_hp.max(1)))));
    }
    let enemy = |u: &&Unit| u.side != side;
    push_roles(&mut out, "threat", roles_of(units.iter().filter(enemy).filter(|u| local(u) < half), deck));
    push_roles(&mut out, "incoming", roles_of(units.iter().filter(enemy).filter(|u| local(u) >= half), deck));
    push_roles(&mut out, "push", roles_of(units.iter().filter(|u| u.side == side && local(u) >= half), deck));
    let mut top: Vec<&Unit> = units.iter().filter(enemy).collect();
    top.sort_by_key(|u| std::cmp::Reverse(perception::value_of(&deck.values, u)));
    for i in 0..TOP_UNITS {
        let u = top.get(i);
        let n = |f: &dyn Fn(&Unit) -> f64| Cell::N(u.map_or(-1.0, |u| f(u)));
        out.push((format!("top{i}_x"), n(&|u| f64::from(s.canon_x(u.x)))));
        out.push((format!("top{i}_y"), n(&|u| f64::from(local(u)))));
        out.push((format!("top{i}_hp"), n(&|u| f64::from(u.hp) / f64::from(u.max_hp.max(1)))));
        out.push((format!("top{i}_air"), n(&|u| f64::from(u8::from(u.data.air)))));
        out.push((format!("top{i}_value"), n(&|u| perception::value_of(&deck.values, u) as f64 / 1000.0)));
    }
    let next = game.side(side).hand.queue().first().and_then(|&i| deck.card(side, i, -1));
    out.push(("next_card".into(), Cell::S(next.map_or("-".into(), |c| c.name))));
    let opp_hand: Vec<CardInfo> = deck.hand(game, 1 - side);
    let count = |f: &dyn Fn(&CardInfo) -> bool| Cell::N(opp_hand.iter().filter(|c| f(c)).count() as f64);
    out.push(("opp_spells".into(), count(&|c| matches!(c.kind, Kind::Spell { .. }))));
    out.push(("opp_air".into(), count(&|c| c.troop().is_some_and(|u| u.air))));
    out.push(("opp_wincon".into(), count(&CardInfo::win_condition)));
    out.push(("opp_min_cost".into(), Cell::N(f64::from(opp_hand.iter().map(|c| c.cost).min().unwrap_or(0)))));
    for (who, s2) in [("own", side), ("opp", 1 - side)] {
        for back in 0..HISTORY {
            let h = hist.recent(s2, back);
            out.push((format!("{who}_last{back}"), Cell::S(h.map_or("-".into(), |h| h.0.clone()))));
            out.push((format!("{who}_last{back}_age"), Cell::N(h.map_or(-1.0, |h| f64::from(p.tick - h.1)))));
        }
    }
    out
}

/// The candidate card's own columns.
fn candidate(game: &Game, p: &PlayRecord, card: &CardInfo) -> Vec<(String, Cell)> {
    let side = p.side;
    let enemies: Vec<Unit> = perception::units(game).into_iter().filter(|u| u.side != side).collect();
    let (_, height) = game.arena_size();
    let threats: Vec<&Unit> = enemies.iter().filter(|u| game.mirror_y(side, u.y) < height / 2).collect();
    let all: Vec<&Unit> = enemies.iter().collect();
    let troop = card.troop();
    let f = |b: bool| Cell::N(f64::from(u8::from(b)));
    let best_spell = all.iter().map(|u| roles::spell_value(card, &all, u.x, u.y)).max().unwrap_or(0);
    vec![
        ("card".into(), Cell::S(card.name.clone())),
        ("cost".into(), Cell::N(f64::from(card.cost))),
        ("affordable".into(), f(card.cost <= p.elixir)),
        ("is_spell".into(), f(matches!(card.kind, Kind::Spell { .. }))),
        ("c_air".into(), f(troop.is_some_and(|u| u.air))),
        ("c_hits_air".into(), f(troop.is_some_and(|u| u.attacks_air))),
        ("c_wincon".into(), f(card.win_condition())),
        ("c_ranged".into(), f(card.ranged())),
        ("c_splash".into(), f(troop.is_some_and(|u| u.area_damage_radius > 0))),
        ("c_hp".into(), Cell::N(troop.map_or(0.0, |u| f64::from(u.hitpoints)))),
        ("c_dps".into(), Cell::N(troop.map_or(0.0, |u| roles::dps(u) as f64))),
        ("c_hits_threat".into(), f(troop.is_some_and(|u| threats.iter().any(|t| roles::can_hit(u, &t.data))))),
        ("c_counter".into(), Cell::N(roles::counter_score(card, &threats) as f64)),
        ("c_spell_value".into(), Cell::N(best_spell as f64)),
    ]
}

/// Appends one CSV line per playable hand card to `out`: `prefix` (the caller's id columns), the label (1 for the
/// card played), then the feature columns. Returns their header, None for an empty hand.
pub fn rows(game: &Game, p: &PlayRecord, deck: &DeckInfo, hist: &History, prefix: &str, out: &mut String) -> Option<String> {
    let base = shared(game, p, deck, hist);
    let mut header = None;
    for card in deck.hand(game, p.side) {
        let cols: Vec<(String, Cell)> = base.iter().cloned().chain(candidate(game, p, &card)).collect();
        header.get_or_insert_with(|| cols.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>().join(","));
        let _ = write!(out, "{prefix},{}", u8::from(card.name == p.card));
        for (_, c) in &cols {
            let _ = match c {
                Cell::N(x) => write!(out, ",{x}"),
                Cell::S(s) => write!(out, ",{s}"),
            };
        }
        out.push('\n');
    }
    header
}
